<script lang="ts">
  // Kış: menünün zemininde yağan kar ve altta alçak yığın (island/pixel-snow.ts). Kartların ve yazıların arkasında durur.
  // Açılış hareketi bitince başlar; `run` kapanınca, pencere gizlenince ve 12 sn dokunulmayınca zamanlayıcı yok, son kare
  // durur. Menü kapanınca tuvaller de kalkar.
  import { pilePainter, SnowClock, snowCell, SnowScene } from '../island/pixel-snow';
  import { START_SNOW_IDLE_MS, startSnow, type GroundSize } from './pixel-start';

  interface Props {
    size: GroundSize;
    /** Açılış bitti, menü açık ve Animasyon Tam. */
    run: boolean;
  }
  let { size, run }: Props = $props();

  let sky: HTMLCanvasElement;
  let pile: HTMLCanvasElement;
  let scene: SnowScene | undefined;
  let draw = () => {};
  const clock = new SnowClock(
    dt => {
      scene?.step(dt);
      draw();
    },
    () => run && !document.hidden,
    START_SNOW_IDLE_MS,
  );

  function fit(canvas: HTMLCanvasElement, w: number, h: number, dpr: number) {
    canvas.width = Math.ceil(w * dpr);
    canvas.height = Math.ceil(h * dpr);
    canvas.style.width = `${canvas.width / dpr}px`;
    canvas.style.height = `${canvas.height / dpr}px`;
    const g = canvas.getContext('2d');
    g?.scale(dpr, dpr);
    return g;
  }

  $effect(() => {
    const { w, h, look } = size;
    const dpr = Math.min(2, Math.max(1, window.devicePixelRatio || 1));
    const cell = snowCell(dpr);
    const next = new SnowScene(w, h, cell, null, Math.random, startSnow(look));
    const flakes = fit(sky, w, h, dpr);
    const ground = fit(pile, w, next.rows * cell, dpr);
    if (!flakes || !ground) return;
    const paintPile = pilePainter(ground, next, cell);
    scene = next;
    draw = () => {
      next.drawFlakes(flakes, h);
      paintPile();
    };
    draw();
  });
  $effect(() => {
    if (run) clock.start();
    else clock.stop();
  });
  $effect(() => {
    const seen = () => (document.hidden ? clock.stop() : clock.start());
    const touches = ['pointermove', 'pointerdown', 'wheel', 'keydown'] as const;
    for (const t of touches) window.addEventListener(t, clock.touch, { passive: true });
    document.addEventListener('visibilitychange', seen);
    return () => {
      clock.stop();
      for (const t of touches) window.removeEventListener(t, clock.touch);
      document.removeEventListener('visibilitychange', seen);
    };
  });
</script>

<div class="snow" style:height="{size.h}px" aria-hidden="true"><canvas bind:this={sky}></canvas><canvas class="pile" bind:this={pile}></canvas></div>

<style>
  .snow {
    position: absolute;
    inset: 0 0 auto;
    pointer-events: none;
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
</style>
