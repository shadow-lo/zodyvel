<script lang="ts">
  // Kış daveti (design/kis-daveti/kis-daveti.html): seçili tema ne olursa olsun kış piksel görünümüyle çizilir. Kar
  // yalnız Animasyon Tam'da ve yalnız davet ekrandayken yağar.
  import { onMount } from 'svelte';
  import Zody from '../../mascot/Zody.svelte';
  import { pixelToneById, toneVars } from '../../lib/pixel';
  import { providePixel } from '../../lib/pixel-look';
  import { WINTER_SIZE } from '../../lib/winter';
  import { paintCard } from '../pixel-card';
  import { pilePainter, SnowClock, snowCell, SnowScene, type SnowSize } from '../pixel-snow';

  interface Props {
    state: 'ask' | 'yes' | 'failed';
    dock: boolean;
    moving: boolean;
    reduce: boolean;
    onyes: () => void;
    onno: () => void;
    ontouch: () => void;
  }
  let { state: step, dock, moving, reduce, onyes, onno, ontouch }: Props = $props();

  const tone = pixelToneById('winter');
  providePixel({ on: true, tone });
  const vars = Object.entries(toneVars(tone)).map(([k, v]) => `${k}:${v}`).join(';');
  const { w: W, h: H } = WINTER_SIZE;
  const SNOW: SnowSize = { flakes: 46, peak: { left: 9, right: 7 }, middle: 2, bar: 0, light: 0.85 };

  const title = $derived(step === 'yes' ? 'Kış geldi!' : step === 'failed' ? 'Kış teması açılamadı' : 'Kış temamızı denemek ister misin?');
  const text = $derived(
    step === 'yes' ? "İstersen Ayarlar › Görünüm'den değiştirirsin."
      : step === 'failed' ? "Ayarlar › Görünüm'den açabilirsin."
        : dock ? 'Ada ve Dock karlı piksel görünüme geçer.' : 'Ada karlı piksel görünüme geçer.',
  );

  let sky: HTMLCanvasElement;
  let pile: HTMLCanvasElement;
  let ground = $state<string | null>(null);

  onMount(() => {
    const dpr = Math.min(2, Math.max(1, window.devicePixelRatio || 1));
    const cell = snowCell(dpr);
    const scene = new SnowScene(W, H, cell, null, Math.random, SNOW);
    const fit = (c: HTMLCanvasElement, h: number) => {
      c.width = Math.ceil(W * dpr);
      c.height = Math.ceil(h * dpr);
      c.style.width = `${c.width / dpr}px`;
      c.style.height = `${c.height / dpr}px`;
      const g = c.getContext('2d');
      g?.scale(dpr, dpr);
      return g;
    };
    const flakes = fit(sky, H);
    const base = fit(pile, scene.rows * cell);
    const stopGround = paintCard(tone, url => (ground = url));
    if (!flakes || !base) return stopGround;
    const paintPile = pilePainter(base, scene, cell);
    const draw = () => {
      scene.drawFlakes(flakes, H);
      paintPile();
    };
    draw();
    const clock = new SnowClock(
      dt => {
        scene.step(dt);
        draw();
      },
      () => moving && !document.hidden,
    );
    clock.start();
    const seen = () => (document.hidden ? clock.stop() : clock.start());
    window.addEventListener('pointermove', clock.touch, { passive: true });
    document.addEventListener('visibilitychange', seen);
    return () => {
      clock.stop();
      stopGround();
      window.removeEventListener('pointermove', clock.touch);
      document.removeEventListener('visibilitychange', seen);
    };
  });
</script>

<div class="winter once" class:reduce role="dialog" aria-label={title} tabindex="-1" style="{vars};--ground:{ground ?? 'none'}" onpointermove={ontouch}>
  <canvas bind:this={sky} aria-hidden="true"></canvas>
  <canvas class="pile" bind:this={pile} aria-hidden="true"></canvas>
  <div class="zody"><Zody mood={step === 'yes' ? 'done' : step === 'failed' ? 'error' : 'idle'} size={104} alive={moving} interactive /></div>
  {#key step}
    <div class="text once" aria-live="polite">
      <h1>{title}</h1>
      <p>{text}</p>
      {#if step === 'ask'}
        <div class="act">
          <button class="yes" onclick={onyes}>Evet, aç</button>
          <button onclick={onno}>Hayır</button>
        </div>
      {/if}
    </div>
  {/key}
</div>

<style>
  .winter {
    position: relative;
    display: grid;
    grid-template-columns: 104px 1fr;
    gap: 18px;
    align-items: center;
    width: 100%;
    height: 100%;
    padding: 22px 26px 30px 22px;
    color: #f2faff;
    --mint: #dff4ff;
    background: var(--ground) 100% 100% / 560px 300px no-repeat, var(--px-sky);
    animation: in 200ms var(--ease) both;
  }
  canvas {
    position: absolute;
    top: 0;
    left: 0;
    pointer-events: none;
  }
  .pile {
    top: auto;
    bottom: 0;
  }
  .zody,
  .text {
    position: relative;
  }
  .zody {
    padding-top: 12px;
  }
  .text {
    animation: rise 240ms var(--ease) 60ms both;
  }
  h1 {
    margin: 0;
    font-size: 19px;
    font-weight: 650;
    line-height: 1.25;
    text-wrap: balance;
  }
  p {
    margin: 6px 0 0;
    font-size: 13px;
    line-height: 1.45;
    color: #c3dbeb;
  }
  .act {
    display: flex;
    gap: 8px;
    margin-top: 14px;
  }
  button {
    height: 34px;
    padding: 0 16px;
    font: inherit;
    font-size: 13px;
    font-weight: 600;
    color: #f2faff;
    background: rgb(176 226 255 / 0.1);
    border: 1px solid rgb(176 226 255 / 0.28);
    border-radius: 12px;
    cursor: pointer;
  }
  button:hover {
    background: rgb(176 226 255 / 0.18);
  }
  .yes {
    color: var(--on-accent);
    background: var(--accent);
    border-color: var(--accent);
  }
  .yes:hover {
    background: var(--accent-soft);
  }
  button:focus-visible {
    outline: 2px solid #fff;
    outline-offset: 2px;
  }
  .reduce,
  .reduce .text {
    animation: none;
  }
  @keyframes in {
    from {
      opacity: 0;
    }
  }
  @keyframes rise {
    from {
      opacity: 0;
      transform: translateY(6px);
    }
  }
</style>
