<script lang="ts">
  // Kış renginde Dock'un bir ucu: köşede sabit kar, fare gelince kısa süre yağan kareler (dock-snow.ts). Zeminin
  // yarısının içinde durur: onunla kayar, köşeden taşmaz. Uygulamaların arkasına uzanmaz.
  import { onMount } from 'svelte';
  import { snowCell } from '../island/pixel-snow';
  import { cornerPile, DockFlakes, SNOW_W, type SnowShow } from './dock-snow';
  import type { Side } from './pixel-dock';

  interface Props {
    side: Side;
    large: boolean;
    show: SnowShow;
  }
  let { side, large, show }: Props = $props();

  let sky: HTMLCanvasElement;
  let pile: HTMLCanvasElement;

  onMount(() => {
    const dpr = Math.min(2, Math.max(1, window.devicePixelRatio || 1));
    const cell = snowCell(dpr);
    const fit = (canvas: HTMLCanvasElement, w: number, h: number) => {
      canvas.width = Math.ceil(w * dpr);
      canvas.height = Math.ceil(h * dpr);
      canvas.style.width = `${canvas.width / dpr}px`;
      canvas.style.height = `${canvas.height / dpr}px`;
      const g = canvas.getContext('2d');
      g?.scale(dpr, dpr);
      return g;
    };
    const cols = cornerPile(large);
    const rows = Math.max(...cols);
    const ground = fit(pile, cols.length * cell, rows * cell);
    if (ground)
      cols.forEach((n, i) => {
        const x = (side === 'left' ? i : cols.length - 1 - i) * cell;
        for (let k = 0; k < n; k++) {
          ground.globalAlpha = k < 2 ? 0.96 : 0.86;
          ground.fillStyle = k === 0 ? '#f6fcff' : k === 1 ? '#d9f0fc' : '#b4dcf2';
          ground.fillRect(x, (rows - n + k) * cell, cell * 0.86, cell * 0.86);
        }
      });
    // Zeminin 1 px kenarı dışında kalan boy.
    const h = (large ? 76 : 48) - 2;
    const g = fit(sky, SNOW_W, h);
    if (!g) return;
    const flakes = new DockFlakes(side, large, h, cell);
    flakes.draw(g);
    return show.add(dt => {
      flakes.step(dt);
      flakes.draw(g);
    });
  });
</script>

<span class="snow {side}" aria-hidden="true"><canvas bind:this={sky}></canvas><canvas class="pile" bind:this={pile}></canvas></span>

<style>
  .snow {
    position: absolute;
    inset: 0 auto 0 0;
    width: min(240px, 100%);
    overflow: hidden;
    border-radius: inherit;
    pointer-events: none;
  }
  .right {
    inset: 0 0 0 auto;
  }
  canvas {
    position: absolute;
    top: 0;
    left: 0;
  }
  .pile {
    top: auto;
    bottom: 0;
  }
  .right canvas {
    left: auto;
    right: 0;
  }
</style>
