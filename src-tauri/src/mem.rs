//! Memoria del sistema (`/proc/meminfo`) y la de cada sesión: su proceso y todos sus descendientes
//! (Claude Code, sus servidores MCP y lo que lance), en RAM y en swap.
use std::collections::HashMap;

/// En bytes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct System {
    pub total: u64,
    pub available: u64,
    pub swap_total: u64,
    pub swap_free: u64,
}

/// Valor en kB de una línea `Clave:   1234 kB` de los ficheros de /proc, en bytes.
fn kb_line(text: &str, key: &str) -> Option<u64> {
    let line = text.lines().find(|l| l.split(':').next() == Some(key))?;
    let n = line.split(':').nth(1)?.split_whitespace().next()?.parse::<u64>().ok()?;
    Some(n * 1024)
}

pub fn parse_meminfo(text: &str) -> Option<System> {
    Some(System {
        total: kb_line(text, "MemTotal")?,
        available: kb_line(text, "MemAvailable")?,
        swap_total: kb_line(text, "SwapTotal").unwrap_or(0),
        swap_free: kb_line(text, "SwapFree").unwrap_or(0),
    })
}

pub fn system() -> Option<System> {
    parse_meminfo(&std::fs::read_to_string("/proc/meminfo").ok()?)
}

/// Memoria de un proceso (o de varios sumados), en bytes.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Usage {
    /// En RAM (VmRSS).
    pub ram: u64,
    /// En swap (VmSwap).
    pub swap: u64,
}

/// Padre y memoria de un proceso, de su `/proc/<pid>/status`. Los hilos del núcleo no tienen
/// VmRSS: cuentan 0.
fn parse_status(text: &str) -> Option<(u32, Usage)> {
    let ppid = text.lines().find_map(|l| l.strip_prefix("PPid:"))?.trim().parse().ok()?;
    let ram = kb_line(text, "VmRSS").unwrap_or(0);
    let swap = kb_line(text, "VmSwap").unwrap_or(0);
    Some((ppid, Usage { ram, swap }))
}

/// Memoria de cada raíz sumando la de todos sus descendientes. `procs`: pid → (padre, memoria).
pub fn sum_trees(procs: &HashMap<u32, (u32, Usage)>, roots: &[u32]) -> HashMap<u32, Usage> {
    let mut kids: HashMap<u32, Vec<u32>> = HashMap::new();
    for (&pid, &(ppid, _)) in procs {
        kids.entry(ppid).or_default().push(pid);
    }
    roots
        .iter()
        .filter(|r| procs.contains_key(r))
        .map(|&root| {
            let (mut total, mut stack) = (Usage::default(), vec![root]);
            while let Some(p) = stack.pop() {
                if let Some((_, u)) = procs.get(&p) {
                    total.ram += u.ram;
                    total.swap += u.swap;
                }
                stack.extend(kids.get(&p).into_iter().flatten().copied());
            }
            (root, total)
        })
        .collect()
}

/// Todos los procesos: pid → (padre, memoria).
fn procs() -> HashMap<u32, (u32, Usage)> {
    std::fs::read_dir("/proc")
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let pid: u32 = e.file_name().to_str()?.parse().ok()?;
            let text = std::fs::read_to_string(e.path().join("status")).ok()?;
            Some((pid, parse_status(&text)?))
        })
        .collect()
}

/// Memoria de cada proceso de `roots` con sus descendientes. RSS suma también las páginas
/// compartidas (el binario de Claude Code, p. ej.): es una cota, no lo que se libera exacto.
pub fn trees(roots: &[u32]) -> HashMap<u32, Usage> {
    sum_trees(&procs(), roots)
}

/// Cuántos descendientes de cada raíz (sin contarla) cumplen `hit`.
fn count_under(procs: &HashMap<u32, (u32, Usage)>, roots: &[u32], hit: impl Fn(u32) -> bool) -> HashMap<u32, usize> {
    let mut kids: HashMap<u32, Vec<u32>> = HashMap::new();
    for (&pid, &(ppid, _)) in procs {
        kids.entry(ppid).or_default().push(pid);
    }
    roots
        .iter()
        .map(|&root| {
            let (mut n, mut stack) = (0, kids.get(&root).cloned().unwrap_or_default());
            while let Some(p) = stack.pop() {
                n += usize::from(hit(p));
                stack.extend(kids.get(&p).into_iter().flatten().copied());
            }
            (root, n)
        })
        .collect()
}

/// ¿Es un comando de Claude Code? Lanza cada Bash y cada Monitor (también los de sus
/// subagentes) con `bash -c source ~/.claude/shell-snapshots/snapshot-…`; sus servidores MCP
/// no pasan por ahí.
fn is_command(cmdline: &str) -> bool {
    cmdline.contains("/shell-snapshots/snapshot-")
}

/// Comandos de Claude Code vivos debajo de cada proceso de `roots`.
pub fn commands(roots: &[u32]) -> HashMap<u32, usize> {
    count_under(&procs(), roots, |pid| {
        std::fs::read(format!("/proc/{pid}/cmdline")).is_ok_and(|c| is_command(&String::from_utf8_lossy(&c)))
    })
}

/// El comando que ejecuta un proceso de Claude Code: va en el script de `bash -c` (tercer
/// argumento) como `… && eval '<comando>' && pwd -P >| /tmp/claude-…-cwd` (desde la 2.1.339,
/// `… && eval '<comando>' < /dev/null && pwd -P >| …`), con sus comillas simples escritas `'"'"'`.
/// Lo de delante (la instantánea de la shell, los arreglos de entorno) no tiene ningún
/// ` && eval '`: el primero es el del comando. Lo cierra la última comilla antes del último
/// ` && pwd -P`, que es el de Claude Code aunque el comando también lo lleve.
fn eval_command(cmdline: &str) -> Option<String> {
    let script = cmdline.split('\0').nth(2)?;
    let a = script.find(" && eval '")? + " && eval '".len();
    let tail = script.rfind(" && pwd -P").unwrap_or(script.len());
    let b = script[..tail].rfind('\'').filter(|&b| b >= a)?;
    Some(script[a..b].replace("'\"'\"'", "'"))
}

/// Un comando de Claude Code en marcha (de la conversación o de un subagente).
#[derive(Debug, Clone, PartialEq)]
pub struct Running {
    pub command: String,
    /// Adónde va su salida: Claude Code la escribe en `…/<sesión>/tasks/<id>.output` mientras
    /// corre (y lo borra al terminar, salvo en segundo plano).
    pub output: std::path::PathBuf,
    /// Cuándo se creó ese fichero (ms).
    pub since: u64,
}

/// Comandos de Claude Code en marcha debajo de `root`, uno por fichero de salida (los subprocesos
/// de una tubería comparten el suyo).
pub fn running(root: u32) -> Vec<Running> {
    let procs = procs();
    let mut kids: HashMap<u32, Vec<u32>> = HashMap::new();
    for (&pid, &(ppid, _)) in &procs {
        kids.entry(ppid).or_default().push(pid);
    }
    let mut out: Vec<Running> = Vec::new();
    let mut stack = kids.get(&root).cloned().unwrap_or_default();
    while let Some(p) = stack.pop() {
        stack.extend(kids.get(&p).into_iter().flatten().copied());
        let Ok(c) = std::fs::read(format!("/proc/{p}/cmdline")) else { continue };
        let c = String::from_utf8_lossy(&c);
        if !is_command(&c) {
            continue;
        }
        let Some(command) = eval_command(&c) else { continue };
        let Ok(output) = std::fs::read_link(format!("/proc/{p}/fd/1")) else { continue };
        if output.extension().is_none_or(|e| e != "output") || out.iter().any(|r| r.output == output) {
            continue;
        }
        let since = std::fs::metadata(&output)
            .and_then(|m| m.created().or_else(|_| m.modified()))
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map_or(0, |d| d.as_millis() as u64);
        out.push(Running { command, output, since });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn meminfo() {
        let t = "MemTotal:       32517120 kB\nMemFree:         7686144 kB\nMemAvailable:   13590528 kB\nSwapTotal:      17775612 kB\nSwapFree:        3103744 kB\n";
        let s = parse_meminfo(t).unwrap();
        assert_eq!(s.total, 32517120 * 1024);
        assert_eq!(s.available, 13590528 * 1024);
        assert_eq!((s.swap_total, s.swap_free), (17775612 * 1024, 3103744 * 1024));
        assert!(parse_meminfo("MemTotal: 1 kB\n").is_none());
    }

    #[test]
    fn status_and_trees() {
        let st = "Name:\tclaude\nPPid:\t1947800\nVmRSS:\t  331776 kB\nVmSwap:\t   20480 kB\n";
        assert_eq!(parse_status(st), Some((1947800, Usage { ram: 331776 * 1024, swap: 20480 * 1024 })));
        assert_eq!(parse_status("Name:\tkthreadd\nPPid:\t0\n"), Some((0, Usage::default())));
        // 10 → 11 → 12, y 13 suelto; 99 no existe.
        let u = |ram, swap| Usage { ram, swap };
        let procs = HashMap::from([(10, (1, u(100, 1))), (11, (10, u(20, 2))), (12, (11, u(3, 0))), (13, (1, u(7, 7)))]);
        let t = sum_trees(&procs, &[10, 11, 99]);
        assert_eq!(t.get(&10), Some(&u(123, 3)));
        assert_eq!(t.get(&11), Some(&u(23, 2)));
        assert!(!t.contains_key(&99));
    }

    #[test]
    fn commands_below() {
        // claude 10: MCP 11 (con su hijo 12) y dos comandos, 13 y 15 (el de un subagente,
        // con 16 debajo); 14 cuelga de otro claude.
        let p = |ppid| (ppid, Usage::default());
        let procs = HashMap::from([(10, p(1)), (11, p(10)), (12, p(11)), (13, p(10)), (14, p(20)), (15, p(10)), (16, p(15))]);
        let n = count_under(&procs, &[10, 20, 99], |pid| [13, 14, 15].contains(&pid));
        assert_eq!(n, HashMap::from([(10, 2), (20, 1), (99, 0)]));
        assert!(is_command(
            "/bin/bash\0-c\0source /home/u/.claude/shell-snapshots/snapshot-bash-1796230556913-7gs9r5.sh 2>/dev/null || true && eval 'python3 x.py'"
        ));
        assert!(!is_command("node\0/home/u/.local/share/algo-mcp/node_modules/.bin/algo-mcp\0stdio"));
    }

    #[test]
    fn command_of_process() {
        // Como lo lanza Claude Code 2.1: instantánea, arreglos de entorno (con su `'eval'` entre
        // comillas) y el comando, con sus comillas simples escapadas.
        let c = "/bin/bash\0-c\0source /home/u/.claude/shell-snapshots/snapshot-bash-1-x.sh 2>/dev/null || true && { 'eval' 'case x in *) ;; esac' 2>/dev/null || :; } && eval 'echo \"a '\"'\"'b'\"'\"'\" && git log' && pwd -P >| /tmp/claude-1-cwd";
        assert_eq!(eval_command(c).as_deref(), Some("echo \"a 'b'\" && git log"));
        // Un comando que a su vez hace `eval '…'`.
        let c = "/bin/bash\0-c\0source /s/shell-snapshots/snapshot-bash-1.sh && eval 'x && eval '\"'\"'y'\"'\"'' && pwd -P >| /tmp/c";
        assert_eq!(eval_command(c).as_deref(), Some("x && eval 'y'"));
        // 2.1.339: script en varias líneas, más arreglos delante y `< /dev/null` detrás. El comando
        // lleva el mismo `' && pwd -P` con que termina el script.
        let c = "/bin/bash\0-c\0source /home/u/.claude/shell-snapshots/snapshot-bash-1-x.sh 2>/dev/null || true && export X='y'\n: && \\builtin shopt -u extglob 2>/dev/null || true && { 'eval' 'case x in *) ;; esac' 2>/dev/null || :; } && eval 'grep -c \"'\"'\"' && pwd -P\" f\nls' < /dev/null && pwd -P >| /tmp/claude-75f4-cwd\0";
        assert_eq!(eval_command(c).as_deref(), Some("grep -c \"' && pwd -P\" f\nls"));
        assert_eq!(eval_command("/bin/bash\0-c\0ls"), None);
    }
}
