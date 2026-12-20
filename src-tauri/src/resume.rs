//! Reanudar las sesiones que se han quedado paradas por el límite de uso (5 h o semanal).
//!
//! Claude Code ya lo hace solo («Usage limit reached · continuing automatically at …»), pero no
//! siempre: se rinde si el reset queda a más de 24 h o tras chocar varias veces seguidas, no lo
//! hace si está desactivado en /rate-limit-options y, si el proceso no está vivo, no hay nadie que
//! espere. Esto es la red: una sesión viva, inactiva, cuyo último turno acabó con el error de
//! límite y que, pasado el reset y un margen para que Claude Code continúe por su cuenta, sigue
//! igual, recibe el mismo mensaje de continuación tecleado en su caja.
use serde_json::Value;
use std::collections::HashMap;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::Duration;

use tauri::{AppHandle, Emitter};

use crate::app::{self, Core, Shared, Snapshot};

/// Margen tras el reset antes de que ccdesk continúe: Claude Code reanuda él mismo en el reset.
const GRACE_S: u64 = 180;
/// Lo que se lee del final del transcript para buscar el error.
const TAIL: u64 = 512 * 1024;
/// Lo que se teclea: lo mismo que manda Claude Code al continuar solo.
pub const MESSAGE: &str = "Se ha restablecido la cuota de uso. Sigue con la tarea en la que estabas cuando se agotó; no repitas lo que ya está hecho.";

/// El turno acabó por el límite de uso.
#[derive(Debug, Clone, PartialEq)]
pub struct LimitHit {
    /// Cuándo se restablece (s), según el error.
    pub resets_at: Option<u64>,
    /// `five_hour`, `seven_day`…
    pub window: Option<String>,
    /// Tras el error se canceló la continuación automática de Claude Code (Esc): quien la canceló
    /// no quiere que siga sola.
    pub cancelled: bool,
}

/// Si el transcript acaba con el error de límite de uso: lo último decisivo (un mensaje de
/// usuario, una respuesta de Claude) es una respuesta de error por límite. Las líneas de sistema,
/// adjuntos, operaciones de cola… no deciden.
pub fn limit_at_end(path: &Path) -> Option<LimitHit> {
    let mut f = std::fs::File::open(path).ok()?;
    let len = f.metadata().ok()?.len();
    let start = len.saturating_sub(TAIL);
    f.seek(SeekFrom::Start(start)).ok()?;
    let mut buf = Vec::new();
    f.read_to_end(&mut buf).ok()?;
    let text = String::from_utf8_lossy(&buf);
    limit_in(&text, start > 0)
}

fn limit_in(text: &str, partial_first: bool) -> Option<LimitHit> {
    let mut lines: Vec<&str> = text.lines().collect();
    if partial_first && !lines.is_empty() {
        lines.remove(0);
    }
    let mut cancelled = false;
    for line in lines.iter().rev() {
        if line.trim().is_empty() {
            continue;
        }
        let Ok(e) = serde_json::from_str::<Value>(line) else { continue };
        match e["type"].as_str() {
            Some("user") => return None,
            Some("assistant") => {
                if e["isApiErrorMessage"].as_bool() != Some(true) {
                    return None;
                }
                let limit = e["apiError"].as_str() == Some("usage_limit_reached") || e["error"].as_str() == Some("rate_limit");
                if !limit {
                    return None;
                }
                let info = if e["apiErrorParams"]["rate_limit_info"].is_object() {
                    &e["apiErrorParams"]["rate_limit_info"]
                } else {
                    &e["quotaLimits"]
                };
                return Some(LimitHit {
                    resets_at: info["resetsAt"].as_u64().or_else(|| info["resetsAt"].as_f64().map(|f| f as u64)),
                    window: info["rateLimitType"].as_str().map(String::from),
                    cancelled,
                });
            }
            Some("system") => {
                let c = e["content"].as_str().unwrap_or("").to_lowercase();
                if c.contains("continue") && c.contains("cancel") {
                    cancelled = true;
                }
            }
            _ => {}
        }
    }
    None
}

/// Lo que recuerda el sondeo entre vueltas.
#[derive(Default)]
pub struct Watch {
    /// Transcript de cada sesión (sid), una vez encontrado.
    paths: HashMap<String, PathBuf>,
    /// Último análisis de cada transcript: tamaño leído y resultado.
    seen: HashMap<String, (u64, Option<LimitHit>)>,
    /// Reset para el que ya se ha tecleado la continuación, por sid: una vez por reset. Si vuelve
    /// a chocar, el error nuevo trae otro reset.
    done: HashMap<String, u64>,
}

/// Cuándo se puede continuar: el reset del error o, si la cuota de esa ventana sigue agotada con
/// un reset posterior (el error puede ser de antes de que la ventana cambiara), ese.
fn effective_reset(hit: &LimitHit, quota: Option<&Value>, now: u64) -> Option<u64> {
    let w = hit.window.as_deref().unwrap_or("five_hour");
    let q = quota.map(|q| &q[w]);
    let exhausted = q.and_then(|q| {
        let pct = q["used_percentage"].as_f64()?;
        let at = q["resets_at"].as_u64()?;
        (pct >= 100.0 && at > now).then_some(at)
    });
    match (hit.resets_at, exhausted) {
        (Some(a), Some(b)) => Some(a.max(b)),
        (a, b) => a.or(b),
    }
}

/// Una vuelta: publica qué sesiones esperan a reanudarse (`Core::resume`, para la barra lateral) y
/// teclea la continuación en las que ya toca.
pub fn tick(app: &AppHandle, core: &Shared, snap: &Snapshot, w: &mut Watch) {
    if !snap.settings.auto_resume {
        core.resume.lock().unwrap().clear();
        return;
    }
    let now = app::now_ms() / 1000;
    let mut waiting = HashMap::new();
    for s in snap.sessions.iter().filter(|s| s.managed && s.status == "idle" && !s.sid.is_empty()) {
        let path = match w.paths.get(&s.sid) {
            Some(p) => p.clone(),
            None => match app::transcript_of(&s.sid, &s.cwd) {
                Some(p) => {
                    w.paths.insert(s.sid.clone(), p.clone());
                    p
                }
                None => continue,
            },
        };
        let len = std::fs::metadata(&path).map_or(0, |m| m.len());
        let hit = match w.seen.get(&s.sid) {
            Some((l, h)) if *l == len => h.clone(),
            _ => {
                let h = limit_at_end(&path);
                w.seen.insert(s.sid.clone(), (len, h.clone()));
                h
            }
        };
        let Some(hit) = hit.filter(|h| !h.cancelled) else { continue };
        let Some(reset) = effective_reset(&hit, snap.quota.as_ref(), now) else { continue };
        if w.done.get(&s.sid) == Some(&reset) {
            continue;
        }
        waiting.insert(s.key.clone(), reset);
        if now < reset + GRACE_S {
            continue;
        }
        w.done.insert(s.sid.clone(), reset);
        let (app, core, key, title) = (app.clone(), core.clone(), s.key.clone(), s.title.clone());
        std::thread::spawn(move || {
            let r = continue_session(&core, &key);
            match r {
                Ok(()) => {
                    app::log(&format!("{key}: reanudada tras el límite de uso"));
                    let _ = app.emit("toast", format!("Reanudada «{title}»: la cuota de uso se ha restablecido"));
                }
                Err(e) => {
                    app::log(&format!("{key}: no se ha podido reanudar tras el límite de uso: {e}"));
                    let _ = app.emit("toast", format!("No se ha podido reanudar «{title}» tras el límite de uso: {e}"));
                }
            }
        });
    }
    // Lo de sesiones que ya no están sobra.
    let sids: Vec<&str> = snap.sessions.iter().map(|s| s.sid.as_str()).collect();
    w.paths.retain(|k, _| sids.contains(&k.as_str()));
    w.seen.retain(|k, _| sids.contains(&k.as_str()));
    *core.resume.lock().unwrap() = waiting;
}

/// Teclea la continuación si la sesión sigue inactiva con la caja de Claude Code a la vista y
/// vacía: nunca sobre un diálogo ni sobre lo que alguien esté escribiendo en la terminal. Si no,
/// lo vuelve a intentar unos minutos.
fn continue_session(core: &Core, key: &str) -> Result<(), String> {
    for _ in 0..60 {
        if let Some(h) = app::host_of(core, key).filter(|_| app::idle_now(core, key)) {
            if app::box_empty(&core.tmux, &h) {
                return app::type_and_enter(core, key, &h, MESSAGE);
            }
        }
        std::thread::sleep(Duration::from_secs(5));
    }
    Err("la sesión no ha quedado inactiva con la caja de texto vacía".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const ERR5H: &str = r#"{"type":"assistant","apiError":"usage_limit_reached","apiErrorParams":{"rate_limit_info":{"status":"rejected","resetsAt":1794265200,"rateLimitType":"five_hour"}},"error":"rate_limit","isApiErrorMessage":true,"message":{"content":[{"type":"text","text":"You've hit your limit"}]}}"#;

    #[test]
    fn detects_limit_at_end() {
        let tail = format!(
            "{{\"type\":\"user\",\"message\":{{\"content\":\"hola\"}}}}\n{ERR5H}\n{}\n{}\n",
            r#"{"type":"system","subtype":"informational","content":"Usage limit reached · continuing automatically at 3pm · esc to cancel"}"#,
            r#"{"type":"system","subtype":"turn_duration"}"#
        );
        let h = limit_in(&tail, false).unwrap();
        assert_eq!(h.resets_at, Some(1_794_265_200));
        assert_eq!(h.window.as_deref(), Some("five_hour"));
        // «esc to cancel» no es una cancelación.
        assert!(!h.cancelled);
    }

    #[test]
    fn resolved_or_cancelled() {
        // Claude Code continuó solo: viene un mensaje de usuario detrás.
        let tail = format!(
            "{ERR5H}\n{}\n{}\n",
            r#"{"type":"system","content":"Usage limit reset · Continuing automatically"}"#,
            r#"{"type":"user","isMeta":true,"origin":{"kind":"auto-continuation"},"message":{"content":"Your claude.ai usage limit has reset."}}"#
        );
        assert_eq!(limit_in(&tail, false), None);
        // Una respuesta normal al final.
        assert_eq!(limit_in(r#"{"type":"assistant","message":{"content":[]}}"#, false), None);
        // Otro error de la API, no de límite.
        assert_eq!(limit_in(r#"{"type":"assistant","isApiErrorMessage":true,"error":"overloaded"}"#, false), None);
        // Cancelada con Esc.
        let tail = format!("{ERR5H}\n{}\n", r#"{"type":"system","content":"Automatic continue cancelled · /rate-limit-options to wait again"}"#);
        assert!(limit_in(&tail, false).unwrap().cancelled);
        // La primera línea de un trozo leído a medias no se tiene en cuenta.
        assert_eq!(limit_in(&format!("{ERR5H}\n"), true), None);
    }

    #[test]
    fn reset_from_quota() {
        let hit = LimitHit { resets_at: Some(1000), window: Some("five_hour".into()), cancelled: false };
        // Sin cuota, o con la cuota ya libre, el del error.
        assert_eq!(effective_reset(&hit, None, 500), Some(1000));
        let q = json!({ "five_hour": { "used_percentage": 40.0, "resets_at": 9000 } });
        assert_eq!(effective_reset(&hit, Some(&q), 500), Some(1000));
        // Agotada con un reset posterior: ese.
        let q = json!({ "five_hour": { "used_percentage": 100.0, "resets_at": 9000 } });
        assert_eq!(effective_reset(&hit, Some(&q), 1500), Some(9000));
        // Sin reset en el error: el de la cuota agotada, o nada.
        let bare = LimitHit { resets_at: None, window: None, cancelled: false };
        assert_eq!(effective_reset(&bare, Some(&q), 1500), Some(9000));
        assert_eq!(effective_reset(&bare, None, 1500), None);
    }
}
