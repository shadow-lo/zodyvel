<script lang="ts">
  // Tek renkli simge: Piksel temasında kare harita (lib/pixel.ts), diğerlerinde içine yazılan bugünkü çizim.
  import type { Snippet } from 'svelte';
  import { iconPath, type PixelIcon } from '../../lib/pixel';
  import { usePixel } from '../../lib/pixel-look';

  interface Props {
    name: PixelIcon;
    /** Boy (px); boşsa kare başına 2 px (22 ya da 14). */
    size?: number;
    color?: string;
    /** Üstü çizili. */
    cut?: boolean;
    children: Snippet;
  }
  let { name, size, color, cut = false, children }: Props = $props();
  const px = usePixel();
  const icon = $derived(px?.on ? iconPath(name, cut) : null);
</script>

{#if icon}
  <svg class="px" viewBox="0 0 {icon.n} {icon.n}" style:width="{size ?? icon.n * 2}px" style:height="{size ?? icon.n * 2}px" style:color aria-hidden="true"><path d={icon.d} /></svg>
{:else}
  {@render children()}
{/if}

<style>
  .px {
    display: block;
    flex: none;
    fill: currentColor;
  }
</style>
