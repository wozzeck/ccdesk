// Lo que se ve bajo cada herramienta, como en la consola: diffs con sus números de línea y las
// primeras líneas de una salida.
import type { FileDiff } from './api';

/** Una fila del diff pintado: cabecera de fichero, salto entre trozos o línea con su número (el del
 *  fichero de después; en las quitadas, el de antes). */
export type DiffRow =
  | { k: 'file'; path: string; tag: string }
  | { k: 'gap' }
  | { k: 'line'; t: ' ' | '+' | '-'; n: number | null; text: string };

/** Filas de los diffs de un resultado, como mucho `max` líneas (las cabeceras no cuentan), y cuántas
 *  quedan fuera (también las que el backend no manda, por largas). `paths`: con el nombre de cada
 *  fichero delante (los de un comando pueden ser varios; el de Edit o Write ya va en la llamada). */
export function diffRows(diffs: FileDiff[], max: number, paths: boolean): { rows: DiffRow[]; hidden: number } {
  const rows: DiffRow[] = [];
  let shown = 0;
  let hidden = 0;
  for (const d of diffs) {
    if (paths && shown < max) rows.push({ k: 'file', path: d.path, tag: d.created ? 'nuevo' : d.deleted ? 'borrado' : '' });
    d.hunks.forEach((h, hi) => {
      if (hi > 0 && shown < max) rows.push({ k: 'gap' });
      let o = h.oldStart;
      let n = h.newStart;
      for (const l of h.lines) {
        if (shown >= max) {
          hidden++;
          continue;
        }
        shown++;
        const c = l[0];
        if (c === '+') rows.push({ k: 'line', t: '+', n: n++, text: l.slice(1) });
        else if (c === '-') rows.push({ k: 'line', t: '-', n: o++, text: l.slice(1) });
        // «\ No newline at end of file»: sin número ni marca.
        else if (c === '\\') rows.push({ k: 'line', t: ' ', n: null, text: l });
        else {
          rows.push({ k: 'line', t: ' ', n, text: l.slice(1) });
          o++;
          n++;
        }
      }
    });
    hidden += d.omitted ?? 0;
  }
  return { rows, hidden };
}

/** Líneas añadidas y quitadas en total, o null si no hay ninguna. */
export function diffDelta(diffs: FileDiff[]): { add: number; del: number } | null {
  let add = 0;
  let del = 0;
  for (const d of diffs) {
    add += d.added;
    del += d.removed;
  }
  return add || del ? { add, del } : null;
}

/** Las primeras `max` líneas de un texto y cuántas quedan. */
export function clip(text: string, max: number): { text: string; hidden: number } {
  const lines = text.replace(/\s+$/, '').split('\n');
  if (lines.length <= max) return { text: lines.join('\n'), hidden: 0 };
  return { text: lines.slice(0, max).join('\n'), hidden: lines.length - max };
}

/** «12 s», «3 min 5 s». Vacío por debajo de 2 s. */
export function elapsed(ms: number): string {
  const s = Math.round(ms / 1000);
  if (!(s >= 2)) return '';
  return s < 60 ? `${s} s` : `${Math.floor(s / 60)} min ${s % 60} s`;
}
