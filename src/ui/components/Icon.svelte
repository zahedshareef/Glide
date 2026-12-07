<script lang="ts" module>
  // Line icons in the spirit of Fluent System Icons, drawn on a 16 px grid in currentColor.
  export type IconName =
    | 'scroll'
    | 'apps'
    | 'live'
    | 'settings'
    | 'chevron-down'
    | 'chevron-right'
    | 'info'
    | 'check'
    | 'warning'
    | 'error'
    | 'pause'
    | 'tray'
    | 'open';
</script>

<script lang="ts">
  let { name, size = 16 }: { name: IconName; size?: number } = $props();
</script>

<svg width={size} height={size} viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1" aria-hidden="true">
  {#if name === 'scroll'}
    <rect x="4" y="1" width="8" height="14" rx="4" /><path d="M8 4v3" />
  {:else if name === 'apps'}
    <rect x="1.5" y="1.5" width="5" height="5" rx="1" /><rect x="9.5" y="1.5" width="5" height="5" rx="1" /><rect
      x="1.5"
      y="9.5"
      width="5"
      height="5"
      rx="1"
    /><rect x="9.5" y="9.5" width="5" height="5" rx="1" />
  {:else if name === 'live'}
    <path d="M1 9h3l2-6 4 10 2-4h3" stroke-linejoin="round" />
  {:else if name === 'settings'}
    <circle cx="8" cy="8" r="2.5" /><path
      d="M8 1v2.5M8 12.5V15M1 8h2.5M12.5 8H15M3 3l1.8 1.8M11.2 11.2L13 13M13 3l-1.8 1.8M4.8 11.2L3 13"
    />
  {:else if name === 'chevron-down'}
    <path d="M4 6l4 4 4-4" />
  {:else if name === 'chevron-right'}
    <path d="M6 4l4 4-4 4" />
  {:else if name === 'info'}
    <circle cx="8" cy="8" r="6.5" /><path d="M8 7v4.5M8 4.6v.4" />
  {:else if name === 'check'}
    <circle cx="8" cy="8" r="6.5" /><path d="M5 8.2l2 2 4-4.4" />
  {:else if name === 'warning'}
    <path d="M8 1.5l6.5 12H1.5z" stroke-linejoin="round" /><path d="M8 6v3.5M8 11.4v.4" />
  {:else if name === 'error'}
    <circle cx="8" cy="8" r="6.5" /><path d="M5.5 5.5l5 5M10.5 5.5l-5 5" />
  {:else if name === 'pause'}
    <path d="M5.5 3v10M10.5 3v10" stroke-width="1.6" />
  {:else if name === 'tray'}
    <path d="M2 12h12M5 9l3-3 3 3" />
  {:else if name === 'open'}
    <path d="M9 2h5v5M14 2L7.5 8.5M12 9.5V14H2V4h4.5" />
  {/if}
</svg>

<style>
  svg {
    flex: none;
    display: block;
  }
</style>
