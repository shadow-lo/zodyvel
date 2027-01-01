<script lang="ts">
  // Başlat menüsünün simgeleri: Sekmeler çubuğunun çizgisi (24 px ızgara, 1,8 çizgi). Kendi çizimimiz. Piksel temasında kare
  // harita (pixel-start.ts); kareler büyük çizilse de `size` kadar yer kaplar, düğmeler kaymaz.
  import { iconPath } from '../lib/pixel';
  import { usePixel } from '../lib/pixel-look';
  import { drawnSize, START_PIXELS, type StartIconName } from './pixel-start';

  let { name, size = 18 }: { name: StartIconName; size?: number } = $props();

  const px = usePixel();
  const icon = $derived(px?.on ? iconPath(START_PIXELS[name][0]) : null);
  const drawn = $derived(icon ? drawnSize(icon.n, size) : size);
</script>

{#if icon}
<svg class="pxi" viewBox="0 0 {icon.n} {icon.n}" width={drawn} height={drawn} style:margin="{(size - drawn) / 2}px" style:--tc={START_PIXELS[name][1] || 'currentColor'} aria-hidden="true"><path d={icon.d} /></svg>
{:else}
<svg viewBox="0 0 24 24" width={size} height={size} aria-hidden="true">
  {#if name === 'home'}
    <path d="M4.5 11 12 4.5 19.5 11v7a2 2 0 0 1-2 2h-11a2 2 0 0 1-2-2z" /><path d="M10 20v-5h4v5" />
  {:else if name === 'apps'}
    <rect x="4" y="4" width="6.5" height="6.5" rx="2" /><rect x="13.5" y="4" width="6.5" height="6.5" rx="2" /><rect x="4" y="13.5" width="6.5" height="6.5" rx="2" /><rect x="13.5" y="13.5" width="6.5" height="6.5" rx="2" />
  {:else if name === 'files'}
    <path d="M4 7.5a2 2 0 0 1 2-2h3.5l2 2.3H18a2 2 0 0 1 2 2V17a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2z" />
  {:else if name === 'projects' || name === 'sessions'}
    <rect x="3.5" y="5" width="17" height="14" rx="4.2" /><path class="eye" d="M9.4 10.4v3.2M14.6 10.4v3.2" />
  {:else if name === 'search'}
    <circle cx="11" cy="11" r="6" /><path d="m20 20-4.6-4.6" />
  {:else if name === 'equals'}
    <path d="M6 9.5h12M6 14.5h12" />
  {:else if name === 'web'}
    <circle cx="12" cy="12" r="8" /><path d="M4 12h16M12 4c2.6 2.4 3.6 5 3.600 8s-1 5.600-3.600 8c-2.600-2.400-3.600-5-3.600-8s1-5.600 3.600-8z" />
  {:else if name === 'doc' || name === 'note'}
    <path d="M7 3.5h7l4 4v13H7zM14 3.5v4h4" />
  {:else if name === 'image'}
    <rect x="4" y="5" width="16" height="14" rx="3" /><path d="m5 17 5-5 4 4 2-2 4 4" />
  {:else if name === 'down'}
    <path d="M12 4v10M7.5 10l4.5 4.5 4.5-4.5M5 19.5h14" />
  {:else if name === 'power'}
    <path d="M12 4v7.5M7.3 7a7.3 7.3 0 1 0 9.4 0" />
  {:else if name === 'windows'}
    <path d="M10.4 6.1L10.7 3.8L13.3 3.8L13.6 6.1L15.1 6.7L16.9 5.3L18.7 7.1L17.3 9L17.9 10.4L20.2 10.7L20.2 13.3L17.9 13.6L17.3 15L18.7 16.9L16.9 18.7L15.1 17.3L13.6 17.9L13.3 20.2L10.7 20.2L10.4 17.9L9 17.3L7.1 18.7L5.3 16.9L6.7 15L6.1 13.6L3.8 13.3L3.8 10.7L6.1 10.4L6.7 8.9L5.3 7.1L7.1 5.3L8.9 6.7z" /><circle cx="12" cy="12" r="2.6" />
  {:else if name === 'dock'}
    <rect x="3.5" y="5" width="17" height="14" rx="3" /><path d="M8 15.5h8" />
  {:else if name === 'lock'}
    <rect x="5" y="11" width="14" height="9" rx="2.5" /><path d="M8 11V8a4 4 0 0 1 8 0v3" />
  {:else if name === 'sleep'}
    <path d="M19.5 14.6A7.8 7.8 0 1 1 9.4 4.5a6.2 6.2 0 0 0 10.1 10.1Z" />
  {:else if name === 'hibernate'}
    <path d="M12 3.5v17M4.6 7.8l14.8 8.4M19.4 7.8 4.6 16.2M9.7 4.8 12 7.1l2.3-2.3M9.7 19.2 12 16.9l2.3 2.3" />
  {:else if name === 'signout'}
    <path d="M13.5 4.5H7a2 2 0 0 0-2 2v11a2 2 0 0 0 2 2h6.5M10 12h10M16.5 8.5 20 12l-3.5 3.5" />
  {:else if name === 'restart'}
    <path d="M19 12a7 7 0 1 1-2-5l2 2M19 4v5h-5" />
  {:else if name === 'check'}
    <path d="m5.5 12.5 4.300 4.300 8.700-9.300" />
  {:else if name === 'plus'}
    <path d="M12 6v12M6 12h12" />
  {:else if name === 'close'}
    <path d="M6 6l12 12M18 6 6 18" />
  {:else if name === 'pen'}
    <path d="M5 19l1-4L16.5 4.5a1.800 1.800 0 0 1 2.600 0l.4.4a1.800 1.800 0 0 1 0 2.600L9 18z" />
  {:else if name === 'calendar'}
    <rect x="4.5" y="5.5" width="15" height="14" rx="3" /><path d="M4.5 10h15M8.5 3.5v3M15.5 3.5v3" />
  {:else if name === 'todos'}
    <rect x="4.5" y="4.5" width="15" height="15" rx="4" /><path d="m8.500 12 2.500 2.500 4.500-5" />
  {:else if name === 'music'}
    <path d="M9 18V6.500l9-2V16" /><circle cx="6.700" cy="18" r="2.300" /><circle cx="15.700" cy="16" r="2.300" />
  {:else if name === 'weather'}
    <path d="M8 13.500a4 4 0 1 1 6.500-4.600M9 3.500v1M3.500 9h1M5 5l.8.800M13.200 5l-.8.800" /><path d="M9.500 19.500a3.300 3.300 0 0 1 .4-6.500 4.500 4.500 0 0 1 8.500 1.200 2.700 2.700 0 0 1-.4 5.300z" />
  {:else if name === 'clock'}
    <circle cx="12" cy="12" r="8" /><path d="M12 7.500V12l3 2" />
  {:else if name === 'limit'}
    <path d="M5.5 17.5a8 8 0 1 1 13 0M12 13l3.5-4" />
  {:else if name === 'usage'}
    <path d="M5 19v-5M12 19V5M19 19v-9" />
  {:else if name === 'changes'}
    <circle cx="7" cy="6" r="2.3" /><circle cx="7" cy="18" r="2.3" /><circle cx="17" cy="9" r="2.3" /><path d="M7 8.3v7.4M17 11.3c0 3-4 3-7.5 4.5" />
  {:else if name === 'timer'}
    <circle cx="12" cy="13.5" r="6.7" /><path d="M12 10v3.5M9.5 3.5h5M18 6.5l1 1" />
  {:else if name === 'system'}
    <rect x="3.5" y="5" width="17" height="11" rx="2.5" /><path d="M9 20h6M12 16v4" />
  {:else}
    <path d="M4 7.5h9.5M18.5 7.5H20M4 16.5h3.5M12.5 16.5H20" /><circle cx="16" cy="7.5" r="2.3" /><circle cx="10" cy="16.5" r="2.3" />
  {/if}
</svg>
{/if}

<style>
  svg {
    display: block;
    flex: none;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.8;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
  .pxi {
    fill: currentColor;
    stroke: none;
  }
  .eye {
    stroke-width: 2.4;
  }
</style>
