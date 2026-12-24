<script lang="ts" module>
  // Yığın ada kapanıp açılınca kaldığı yerden sürer (yalnız birkaç yüz sayı; tuvaller kapanınca kalkar).
  let kept: Int16Array | null = null;
</script>

<script lang="ts">
  // Piksel temasının kış rengi: zemin ile içerik arasında yağan kar ve altta biriken yığın (pixel-snow.ts). Yalnız ada
  // açıkken DOM'da. Ada kapanınca, pencere gizlenince, 30 sn dokunulmayınca ve Animasyon Az/Kapalı'da zamanlayıcı yok;
  // son kare durur.
  import { untrack } from 'svelte';
  import { fade } from 'svelte/transition';
  import { WINDOW } from '../levels';
  import { PILE_ROWS, pilePainter, SnowClock, snowCell, SnowScene } from '../pixel-snow';

  interface Props {
    /** Adanın boyu. */
    w: number;
    h: number;
    open: boolean;
    /** Animasyon Tam. */
    moving: boolean;
    dock: boolean;
    fadeMs: number;
  }
  let { w, h, open, moving, dock, fadeMs }: Props = $props();

  let sky: HTMLCanvasElement;
  let pile: HTMLCanvasElement;
  const dpr = Math.min(2, Math.max(1, window.devicePixelRatio || 1));
  const cell = snowCell(dpr);
  const pileH = PILE_ROWS * cell;

  let scene: SnowScene | undefined;
  let draw = () => {};
  const clock = new SnowClock(
    dt => {
      scene?.step(dt);
      draw();
    },
    () => open && moving && !document.hidden,
  );

  function fit(canvas: HTMLCanvasElement, width: number, height: number) {
    canvas.width = Math.ceil(width * dpr);
    canvas.height = Math.ceil(height * dpr);
    canvas.style.width = `${canvas.width / dpr}px`;
    canvas.style.height = `${canvas.height / dpr}px`;
    const g = canvas.getContext('2d');
    g?.scale(dpr, dpr);
    return g;
  }

  // Sahne yalnız genişlik gerçekten değişince kurulur; yoksa taneler her seferinde baştan dağılır.
  const width = $derived(w);
  $effect(() => {
    const flakes = fit(sky, width, WINDOW.h);
    const ground = fit(pile, width, pileH);
    if (!flakes || !ground) return;
    const next = new SnowScene(width, untrack(() => h), cell, kept);
    kept = next.heights;
    const paintPile = pilePainter(ground, next, cell);
    scene = next;
    draw = () => {
      next.drawFlakes(flakes, WINDOW.h);
      paintPile();
    };
    draw();
  });
  $effect(() => {
    if (scene) scene.floor = h;
  });
  $effect(() => {
    if (open && moving) clock.start();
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

<!-- Kapanışta blok donar, etki çalışmaz: zamanlayıcıyı geçişin olayları durdurur; yarıda yeniden açılırsa yine onlar başlatır. -->
<div class="snow" class:dock style:width="{w}px" style:height="{h}px" transition:fade|global={{ duration: fadeMs }} onoutrostart={() => clock.stop()} onintrostart={() => clock.start()} aria-hidden="true">
  <canvas bind:this={sky}></canvas>
  <canvas class="pile" bind:this={pile} style:transform="translateY({h - pileH}px)"></canvas>
</div>

<style>
  /* .content ile aynı yer: ada kapanırken yığın yerinde kalır, daralan şekil onu kırpar. */
  .snow {
    position: absolute;
    top: 0;
    left: 50%;
    transform: translateX(-50%);
    pointer-events: none;
  }
  .snow.dock {
    top: auto;
    bottom: 0;
    left: 0;
    transform: none;
  }
  canvas {
    position: absolute;
    top: 0;
    left: 0;
  }
  /* Sekme değişince yığın adanın alt kenarıyla aynı sürede ve aynı eğriyle iner, çıkar. */
  .pile {
    transition: transform var(--morph) var(--shrink);
  }
  :global(.island.grow) .pile {
    transition-timing-function: var(--spring-open);
  }
  .dock .pile {
    transition: none;
  }
</style>
