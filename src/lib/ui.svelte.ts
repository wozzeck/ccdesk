// Preferencias de presentación que leen componentes sueltos (sin pasarlas de prop en prop).
// App las actualiza con cada snapshot.
export const ui = $state({
  /** Enseñar en la conversación las imágenes que Claude mira o que se le pegan. */
  showMedia: true,
  /** Interruptor de la cabecera: las herramientas del turno en curso, desplegadas como en la
   *  consola; apagado, sólo lo que está en marcha (cada llamada se pliega al terminar). */
  toolsOpen: true,
  /** Alto (px) del cuadro de las herramientas del turno, elegido con el ratón; 0: el de por defecto. */
  toolsBoxH: 0,
});

/** Guardar ajustes desde un componente suelto (App lo conecta a los ajustes de la app). */
export const uiHooks: { save: (patch: { toolsBoxH?: number }) => void } = { save: () => {} };
