import { slide, type TransitionConfig } from 'svelte/transition';
import { cubicOut } from 'svelte/easing';

/** Lo que dura un despliegue: lo bastante para seguir con la vista lo que se mueve, sin hacer esperar. */
export const UNFOLD_MS = 200;
const reduced = typeof matchMedia === 'function' ? matchMedia('(prefers-reduced-motion: reduce)') : null;

/** Un cuadro que aparece o desaparece (la salida de una herramienta, un grupo que se despliega): crece
 *  en altura desde su borde de arriba con un fundido, y al irse se encoge hacia arriba; lo de debajo se
 *  desplaza suave en vez de saltar. `quiet`: sin animación (al cargar o cambiar de conversación, cuando
 *  no aparece nada sino que se pinta otra cosa entera), y tampoco si el sistema pide menos movimiento. */
export function unfold(node: Element, { quiet = false }: { quiet?: boolean } = {}): TransitionConfig {
  const duration = quiet || reduced?.matches ? 0 : UNFOLD_MS;
  const s = slide(node, { duration, easing: cubicOut });
  const css = s.css;
  // `slide` solo funde el primer 5 %; el fundido entero acompaña al crecimiento (la última `opacity` manda).
  // Svelte trocea este CSS por «;» y se para en el primer trozo vacío: un solo «;» entre declaraciones.
  return {
    ...s,
    css: (t, u) => {
      const base = css ? css(t, u).replace(/[;\s]+$/, '') : '';
      return (base ? base + ';' : '') + `opacity: ${t}`;
    },
  };
}
