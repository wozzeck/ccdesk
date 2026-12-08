<script lang="ts">
  // Iconos de la interfaz (trazos al estilo Lucide, licencia ISC), en el color del texto.
  interface Props {
    name: 'terminal' | 'todo' | 'settings' | 'send' | 'up' | 'down' | 'folder' | 'ram' | 'unfold' | 'maximize' | 'minimize';
    size?: number;
  }
  let { name, size = 17 }: Props = $props();
</script>

<svg
  class="ico"
  width={size}
  height={size}
  viewBox="0 0 24 24"
  fill="none"
  stroke="currentColor"
  stroke-width="1.8"
  stroke-linecap="round"
  stroke-linejoin="round"
  aria-hidden="true"
>
  {#if name === 'ram'}
    <path d="M6 19v-3M10 19v-3M14 19v-3M18 19v-3M8 11V9M12 11V9M16 11V9M2 15h20" />
    <path
      d="M2 7a2 2 0 0 1 2-2h16a2 2 0 0 1 2 2v1.1a2 2 0 0 0 0 3.837V17a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2v-5.1a2 2 0 0 0 0-3.837Z"
    />
  {:else if name === 'terminal'}
    <rect x="3" y="4" width="18" height="16" rx="2.5" />
    <path d="m7.5 10 2.5 2.5-2.5 2.5" />
    <path d="M12.5 15.5h4" />
  {:else if name === 'todo'}
    <rect x="3" y="4.5" width="6" height="6" rx="1.2" />
    <path d="m3.5 17 2 2 3.5-3.5" />
    <path d="M13 7.5h8" />
    <path d="M13 12.5h8" />
    <path d="M13 17.5h8" />
  {:else if name === 'settings'}
    <path
      d="M12.22 2h-.44a2 2 0 0 0-2 2v.18a2 2 0 0 1-1 1.73l-.43.25a2 2 0 0 1-2 0l-.15-.08a2 2 0 0 0-2.73.73l-.22.38a2 2 0 0 0 .73 2.73l.15.1a2 2 0 0 1 1 1.72v.51a2 2 0 0 1-1 1.74l-.15.09a2 2 0 0 0-.73 2.73l.22.38a2 2 0 0 0 2.73.73l.15-.08a2 2 0 0 1 2 0l.43.25a2 2 0 0 1 1 1.73V20a2 2 0 0 0 2 2h.44a2 2 0 0 0 2-2v-.18a2 2 0 0 1 1-1.73l.43-.25a2 2 0 0 1 2 0l.15.08a2 2 0 0 0 2.73-.73l.22-.39a2 2 0 0 0-.73-2.73l-.15-.08a2 2 0 0 1-1-1.74v-.5a2 2 0 0 1 1-1.74l.15-.09a2 2 0 0 0 .73-2.73l-.22-.38a2 2 0 0 0-2.73-.73l-.15.08a2 2 0 0 1-2 0l-.43-.25a2 2 0 0 1-1-1.73V4a2 2 0 0 0-2-2z"
    />
    <circle cx="12" cy="12" r="3" />
  {:else if name === 'send'}
    <!-- Triángulo de «enviar» relleno, como en las apps de mensajería. -->
    <path
      d="M4.4 3.6 21 11.1a1 1 0 0 1 0 1.8L4.4 20.4a1 1 0 0 1-1.38-1.2L5.4 12 3.02 4.8A1 1 0 0 1 4.4 3.6Z"
      fill="currentColor"
      stroke="none"
    />
  {:else if name === 'unfold'}
    <!-- Desplegar: flechas que se separan de la línea de pliegue. -->
    <path d="M12 22v-6M12 8V2M4 12H2M10 12H8M16 12h-2M22 12h-2" />
    <path d="m15 19-3 3-3-3" />
    <path d="m15 5-3-3-3 3" />
  {:else if name === 'maximize'}
    <path d="M15 3h6v6M9 21H3v-6M21 3l-7 7M3 21l7-7" />
  {:else if name === 'minimize'}
    <path d="M4 14h6v6M20 10h-6V4M14 10l7-7M3 21l7-7" />
  {:else if name === 'up'}
    <path d="m18 15-6-6-6 6" />
  {:else if name === 'down'}
    <path d="m6 9 6 6 6-6" />
  {:else if name === 'folder'}
    <path
      d="M20 20a2 2 0 0 0 2-2V8a2 2 0 0 0-2-2h-7.9a2 2 0 0 1-1.69-.9L9.6 3.9A2 2 0 0 0 7.93 3H4a2 2 0 0 0-2 2v13a2 2 0 0 0 2 2Z"
    />
  {/if}
</svg>
