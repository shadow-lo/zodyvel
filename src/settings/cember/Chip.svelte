<script lang="ts">
  // Öğenin küçük simgesi: uygulamada kendi simgesi, diğerlerinde kendi renginde çizim.
  import { lineIcon } from '../../ring/icons';

  let { icon, color, image, size = 30 }: { icon: string; color?: string; image?: string | null; size?: number } = $props();
  const line = $derived(lineIcon(icon));
</script>

<span class="chip" style:width="{size}px" style:height="{size}px" style:color={color ?? null} aria-hidden="true">
  {#if image}
    <img src={image} alt="" draggable="false" />
  {:else}
    <svg viewBox="0 0 24 24">
      {#if line.soft}<path class="f" d={line.d.split(/(?=M)/)[0]} />{/if}
      <path d={line.d} />
    </svg>
  {/if}
</span>

<style>
  .chip {
    flex: none;
    display: grid;
    place-items: center;
    border-radius: 9px;
    background: var(--surface-2);
  }
  img {
    width: 74%;
    height: 74%;
    object-fit: contain;
  }
  svg {
    width: 63%;
    height: 63%;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.7;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
  .f {
    fill: currentColor;
    fill-opacity: 0.24;
    stroke: none;
  }
</style>
