<script lang="ts">
  // Panel simgesi: Piksel'de kare harita, diğer görünümlerde içine yazılan bugünkü çizim. Kareler büyük çizilse de `box`
  // kadar yer kaplar; satırlar ve düğmeler kaymaz. Rengi pixel-panel.css verir (Şeker'de --tc).
  import type { Snippet } from 'svelte';
  import { iconPath, type PixelIcon } from '../../lib/pixel';
  import { usePixel } from '../../lib/pixel-look';
  import { PANEL_COLORS, pixSize } from './pixel-panel';

  let { name, box = 18, children }: { name: PixelIcon; box?: number; children: Snippet } = $props();
  const px = usePixel();
  const icon = $derived(px?.on ? iconPath(name) : null);
  const size = $derived(icon ? pixSize(icon.n, box) : box);
</script>

{#if icon}
  <svg class="pix" viewBox="0 0 {icon.n} {icon.n}" style:width="{size}px" style:height="{size}px" style:margin="{(box - size) / 2}px" style:--tc={px?.tone.colorTabs ? PANEL_COLORS[name] : undefined} aria-hidden="true"><path d={icon.d} /></svg>
{:else}
  {@render children()}
{/if}

<style>
  .pix {
    display: block;
    flex: none;
    fill: currentColor;
  }
</style>
