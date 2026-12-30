<script lang="ts">
  import { lineIcon, pixelIcon } from './icons';
  import type { RingTheme } from './themes';

  let { name, tile, image, kind }: { name: string; tile?: string | null; image?: string | null; kind: RingTheme['icons'] } = $props();
  const line = $derived(lineIcon(name));
  const pixel = $derived(pixelIcon(name));
</script>

{#snippet drawn()}
  <svg class="i" viewBox="0 0 24 24" aria-hidden="true">
    {#if line.soft}<path class="f" d={line.d.split(/(?=M)/)[0]} />{/if}
    <path d={line.d} />
  </svg>
{/snippet}

{#if image}
  <img class="pic" src={image} alt="" draggable="false" />
{:else if kind === 'pixel'}
  <svg class="i p" viewBox="0 0 11 11" aria-hidden="true"><path transform="translate(0 {pixel.top})" d={pixel.d} /></svg>
{:else if tile}
  <span class="app" style:--tile={tile}>{@render drawn()}</span>
{:else}
  {@render drawn()}
{/if}
