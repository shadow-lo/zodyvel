<script lang="ts">
  // 25 ve 26 Aralık'ın Noel ağacı (design/noel/noel-agaci.html görünüm A, yazısız): 0 ve 1'lerden dönen ağaç. En çok 30
  // kare/sn, yalnız bu sahne açıkken; Animasyon Az ve Kapalı'da tek kare çizilir. Tıklayınca kapanır.
  import { onMount } from 'svelte';
  import { treePainter } from '../tree-paint';

  let { still = false, reduce = false, onclose }: { still?: boolean; reduce?: boolean; onclose: () => void } = $props();

  const FRAME_MS = 32;
  let canvas: HTMLCanvasElement;

  onMount(() => {
    const paint = treePainter(canvas, Math.min(3, Math.max(1, window.devicePixelRatio || 1)));
    if (still) return paint(5000, true);
    const start = performance.now();
    let last = -Infinity;
    let frame = requestAnimationFrame(function loop(now) {
      frame = requestAnimationFrame(loop);
      if (now - last < FRAME_MS) return;
      last = now;
      paint(Math.max(0, now - start));
    });
    return () => cancelAnimationFrame(frame);
  });
</script>

<button class="tree once" class:reduce onclick={onclose} aria-label="Noel ağacı, kapat" title="Kapat">
  <canvas bind:this={canvas} aria-hidden="true"></canvas>
</button>

<style>
  .tree {
    display: block;
    width: 100%;
    height: 100%;
    padding: 0;
    animation: tree-in 200ms var(--ease) both;
  }
  .tree.reduce {
    animation: none;
  }
  canvas {
    display: block;
    width: 300px;
    height: 236px;
    pointer-events: none;
  }
  @keyframes tree-in {
    from {
      opacity: 0;
    }
  }
</style>
