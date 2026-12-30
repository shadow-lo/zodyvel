<script lang="ts">
  // Karo panellerinin küçük simgeleri: Piksel'de kare harita, diğerlerinde çizgi (eskiz: design/dock-widget-panel).
  import type { PixelIcon } from '../../../lib/pixel';
  import Pix from '../Pix.svelte';

  const ICONS = {
    prev: ['prev', 'M7 6v12M18 6l-8 6 8 6z'],
    next: ['next', 'M17 6v12M6 6l8 6-8 6z'],
    pause: ['pause', 'M9 6.5v11M15 6.5v11'],
    play: ['play', 'M8.5 6l9.5 6-9.5 6z'],
    plus: ['plus', 'M12 5v14M5 12h14'],
    minus: ['undo', 'M5 12h14'],
    set: ['set', 'M4 7h8.8M17.2 7H20M4 17h2.8M11.2 17H20M17.2 7a2.2 2.2 0 1 1-4.4 0 2.2 2.2 0 0 1 4.4 0M11.2 17a2.2 2.2 0 1 1-4.4 0 2.2 2.2 0 0 1 4.4 0'],
    ne: ['ne', 'M8 16L17 7M9.5 7H17v7.5'],
    ok: ['ok', 'M5 12.5l4.5 4.5L19 7.5'],
  } as const satisfies Record<string, readonly [PixelIcon, string]>;

  let { name, size = 16 }: { name: keyof typeof ICONS; size?: number } = $props();
</script>

<Pix name={ICONS[name][0]} box={size}><svg class="i-{name}" viewBox="0 0 24 24" width={size} height={size} aria-hidden="true"><path d={ICONS[name][1]} /></svg></Pix>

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
  .i-prev,
  .i-next,
  .i-play {
    fill: currentColor;
  }
  .i-plus,
  .i-minus {
    stroke-width: 2.4;
  }
  .i-ok {
    stroke-width: 3;
  }
  .i-pause {
    stroke-width: 3.4;
  }
</style>
