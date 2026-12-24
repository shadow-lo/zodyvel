<script lang="ts">
  // Halka: dolu kısmı `part` kadar (0..1). Hareketsiz; değer değişince yeniden çizilir.
  let { part, size, color = 'var(--text)' }: { part: number; size: number; color?: string } = $props();
</script>

<svg class="ring" width={size} height={size} viewBox="0 0 64 64" aria-hidden="true">
  <circle cx="32" cy="32" r="27" />
  {#if part > 0}<circle cx="32" cy="32" r="27" pathLength="100" stroke-dasharray="{Math.min(1, part) * 100} 100" transform="rotate(-90 32 32)" style:stroke={color} stroke-linecap="round" />{/if}
</svg>

<style>
  svg {
    display: block;
    flex: none;
  }
  circle {
    fill: none;
    stroke: rgb(255 255 255 / 0.14);
    stroke-width: 7;
  }
</style>
