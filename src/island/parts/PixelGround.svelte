<script lang="ts">
  // Piksel temasının zemini: koyu renk, iki yumuşak ışık ve köşelere doğru parlayan küçük kareler. Ada açılınca ve renk
  // değişince bir kez çizilir; sonra hiçbir şey kıpırdamaz. Ada kapanınca tuval kaldırılır (Island.svelte).
  import type { PixelTone } from '../../lib/pixel';
  import { WINDOW } from '../levels';
  import { groundCells, GROUND_LIGHTS } from '../pixel-ground';

  let { tone }: { tone: PixelTone } = $props();

  function paint(canvas: HTMLCanvasElement, tone: PixelTone) {
    const draw = (t: PixelTone) => {
      const { w, h } = WINDOW;
      const dpr = Math.min(2, Math.max(1, window.devicePixelRatio || 1));
      canvas.width = Math.ceil(w * dpr);
      canvas.height = Math.ceil(h * dpr);
      const g = canvas.getContext('2d', { alpha: false });
      if (!g) return;
      g.scale(dpr, dpr);
      const sky = g.createLinearGradient(0, 0, 0, h);
      t.sky.forEach((c, i) => sky.addColorStop(i / (t.sky.length - 1), c));
      g.fillStyle = sky;
      g.fillRect(0, 0, w, h);
      for (const l of GROUND_LIGHTS) {
        const haze = g.createRadialGradient(l.x, l.y, 0, l.x, l.y, l.r);
        haze.addColorStop(0, `rgb(${t.haze} / ${l.a})`);
        haze.addColorStop(1, `rgb(${t.haze} / 0)`);
        g.fillStyle = haze;
        g.fillRect(0, 0, w, h);
      }
      // Tek renk, kare başına yalnız saydamlık değişir: renk dizgisi binlerce kez ayrıştırılmaz.
      g.fillStyle = `rgb(${t.dot})`;
      groundCells(w, h, (x, y, a) => {
        g.globalAlpha = a;
        g.fillRect(x, y, 3, 3);
      });
    };
    draw(tone);
    return { update: draw };
  }
</script>

<canvas use:paint={tone} aria-hidden="true"></canvas>

<style>
  canvas {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    pointer-events: none;
  }
</style>
