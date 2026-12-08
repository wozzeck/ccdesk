// Cuadro de las herramientas del turno en curso: lo que hace Claude se ve dentro de un cuadro de alto
// fijo donde el texto hace scroll (pegado al final, como una consola), para que la conversación no
// salte con cada llamada que se despliega o se pliega. Nace y muere con el mismo alto aunque el texto
// no lo llene (por defecto, BOX_LINES líneas de herramienta); solo cambia si lo arrastras por su asa
// de arriba o lo maximizas. En los dos casos el borde de abajo se queda quieto en la pantalla y es el
// de arriba el que se mueve: el asa va siempre bajo el ratón.

export interface ToolBoxOpts {
  /** En cuadro. Si no, el grupo va con su alto natural (uno de otro turno que abres a mano). */
  boxed: boolean;
  /** Maximizado: ocupa la vista de la conversación (alto fijo también, medido al maximizar). */
  maxed: boolean;
  /** Alto elegido a mano, en px; 0: el de por defecto (BOX_LINES líneas). */
  cap: number;
  /** Nuevo alto arrastrando el asa (`done` al soltar). */
  onCap: (h: number, done: boolean) => void;
}

export const BOX_MIN = 80;
/** Alto de por defecto, en líneas de herramienta. */
export const BOX_LINES = 10;
/** Aire entre el cuadro maximizado y los bordes de la vista. */
const EDGE = 8;

/** El contenedor con scroll en el que vive el cuadro (la conversación o el visor de un subagente). */
function scrollParent(el: HTMLElement): HTMLElement | null {
  for (let p = el.parentElement; p; p = p.parentElement) {
    if (/(auto|scroll)/.test(getComputedStyle(p).overflowY)) return p;
  }
  return null;
}

/** Va en el envoltorio del grupo (`.tool-box`), que lleva el asa (`.tbox-grip`) y la lista
 *  (`.tool-list`, la que hace scroll, con el contenido en su primer hijo). */
export function toolBox(node: HTMLElement, opts: ToolBoxOpts) {
  let o = opts;
  const list = node.querySelector<HTMLElement>(':scope > .tool-list')!;
  const content = list.firstElementChild as HTMLElement;
  /** Alto de por defecto: BOX_LINES líneas, medidas al nacer (con la letra y el zoom de ese momento). */
  let defH = 0;
  function measureDefault() {
    const head = content.querySelector('.tool-head');
    const line = head ? head.getBoundingClientRect().height : 21;
    const gap = parseFloat(getComputedStyle(content).rowGap) || 0;
    const cs = getComputedStyle(list);
    const pad = (parseFloat(cs.paddingTop) || 0) + (parseFloat(cs.paddingBottom) || 0);
    return Math.round(BOX_LINES * line + (BOX_LINES - 1) * gap + pad);
  }
  /** Alto maximizado (0: sin maximizar). */
  let maxH = 0;
  /** Alto mientras se arrastra el asa (0: sin arrastrar). */
  let dragH = 0;
  /** Pegado al final: lo nuevo queda a la vista. Se suelta si subes; vuelve si bajas al final. */
  let stuck = true;
  let lastTop = 0;

  const height = () => dragH || maxH || o.cap || (defH ||= measureDefault());

  function setH(h: number) {
    list.style.height = h + 'px';
    list.classList.add('scrolls');
    if (stuck) list.scrollTop = list.scrollHeight;
  }
  /** Cambia el alto con el borde de abajo quieto en la pantalla: el de arriba sube o baja. */
  function keepBottom(h: number) {
    const sc = scrollParent(node);
    const b0 = node.getBoundingClientRect().bottom;
    setH(h);
    if (sc) sc.scrollTop += node.getBoundingClientRect().bottom - b0;
  }
  /** Lo que cabe en la vista de la conversación, y la vista llevada a él (arriba, la línea del grupo). */
  function maximize() {
    const sc = scrollParent(node);
    const group = node.parentElement ?? node;
    if (!sc) {
      maxH = Math.round(window.innerHeight * 0.8);
      setH(maxH);
      return;
    }
    const above = list.getBoundingClientRect().top - group.getBoundingClientRect().top; // línea, asa, bordes
    const below = node.getBoundingClientRect().bottom - list.getBoundingClientRect().bottom;
    // lo que tapa el fondo de la vista (la barra de «trabajando» va encima del relleno de abajo)
    const inner = sc.firstElementChild;
    const pad = inner ? parseFloat(getComputedStyle(inner).paddingBottom) || 0 : 0;
    maxH = Math.max(BOX_MIN, Math.round(sc.clientHeight - above - below - pad - EDGE));
    setH(maxH);
    sc.scrollTop += group.getBoundingClientRect().top - sc.getBoundingClientRect().top - EDGE;
  }

  function apply() {
    if (!o.boxed) {
      maxH = 0;
      list.style.height = '';
      list.classList.remove('scrolls');
      return;
    }
    if (dragH) return; // lo lleva el arrastre
    if (o.maxed && !maxH) maximize();
    else if (!o.maxed && maxH) {
      maxH = 0;
      keepBottom(height());
    } else setH(height());
  }

  const onScroll = () => {
    const top = list.scrollTop;
    if (list.scrollHeight - top - list.clientHeight < 4) stuck = true;
    else if (top < lastTop - 1) stuck = false;
    lastTop = top;
  };
  // La rueda mueve el cuadro mientras pueda; en sus extremos, la conversación (como cualquier
  // scroll anidado). Lo que mueve el cuadro no llega a la conversación: no la suelta del final.
  const onWheel = (e: WheelEvent) => {
    if (!list.classList.contains('scrolls')) return;
    const can = e.deltaY < 0 ? list.scrollTop > 0 : list.scrollTop + list.clientHeight < list.scrollHeight - 1;
    if (can) e.stopPropagation();
  };
  // Asa: arrastrarla cambia el alto (de todos los cuadros, y se recuerda). Hacia arriba, más alto; el
  // borde de abajo no se mueve. El clic no llega a la conversación: no la suelta del final.
  const onDown = (e: PointerEvent) => {
    const grip = (e.target as Element).closest<HTMLElement>('.tbox-grip');
    if (!grip || e.button !== 0) return;
    e.preventDefault();
    e.stopPropagation();
    const y0 = e.clientY;
    const h0 = list.getBoundingClientRect().height;
    const sc = scrollParent(node);
    const top = Math.max(BOX_MIN, (sc ? sc.clientHeight : window.innerHeight) - 2 * EDGE);
    const clamp = (y: number) => Math.round(Math.max(BOX_MIN, Math.min(top, h0 + y0 - y)));
    try {
      grip.setPointerCapture(e.pointerId); // sigue al ratón aunque salga del asa
    } catch {
      /* sin captura (puntero que ya no existe): el arrastre sigue mientras esté encima */
    }
    node.classList.add('dragging');
    document.documentElement.classList.add('tbox-resizing');
    dragH = h0;
    const move = (ev: PointerEvent) => {
      const h = clamp(ev.clientY);
      if (h === dragH) return;
      dragH = h;
      keepBottom(h);
    };
    const up = (ev: PointerEvent) => {
      grip.removeEventListener('pointermove', move);
      grip.removeEventListener('pointerup', up);
      grip.removeEventListener('pointercancel', up);
      node.classList.remove('dragging');
      document.documentElement.classList.remove('tbox-resizing');
      move(ev);
      const h = dragH;
      dragH = 0;
      if (h === h0) return; // un clic sin mover: todo como estaba
      maxH = 0; // arrastrar deja de estar maximizado
      o = { ...o, maxed: false, cap: h };
      o.onCap(h, true);
    };
    grip.addEventListener('pointermove', move);
    grip.addEventListener('pointerup', up);
    grip.addEventListener('pointercancel', up);
  };
  // El ratón sobre el asa no hace nada más (seleccionar, parar el deslizamiento de la conversación).
  const stop = (e: Event) => {
    if ((e.target as Element).closest('.tbox-grip')) e.stopPropagation();
  };

  const ro = new ResizeObserver(() => apply());
  ro.observe(content);
  list.addEventListener('scroll', onScroll, { passive: true });
  list.addEventListener('wheel', onWheel, { passive: true });
  node.addEventListener('pointerdown', onDown);
  node.addEventListener('mousedown', stop);
  apply();

  return {
    update(next: ToolBoxOpts) {
      o = next;
      apply();
    },
    destroy() {
      ro.disconnect();
      list.removeEventListener('scroll', onScroll);
      list.removeEventListener('wheel', onWheel);
      node.removeEventListener('pointerdown', onDown);
      node.removeEventListener('mousedown', stop);
      document.documentElement.classList.remove('tbox-resizing');
    },
  };
}
