<script lang="ts">
  // Minimal mod (4.12.2026; eskiz design/minimal-mod.html): ada yalnız Zody. Yazı, ara boy, mini pencere yok.
  // · Gözler durumu söyler: boşta beyaz; AI çalışıyor turuncu göz; onay/soru turuncu göz + turuncu çerçeve;
  //   bitti yeşil göz + yeşil çerçeve; hata kırmızı.
  // · Müzik çalıyorsa Zody'nin solunda küçük plak çentiği (basınca müzik), Zodymetre/mod sürüyorsa sağında
  //   halka + ibre çentiği (basınca Bugün/Modlar).
  // Hareket yalnız transform/opacity: plak yalnız müzik çalarken steps() ile, ibre saniyede bir adım döner;
  // boşta hiçbir şey kıpırdamaz. Saniyelik JS sayacı yok (halka dakikada bir güncellenir).
  import Zody from '../../mascot/Zody.svelte';
  import { minimalView, type NotchTarget, type NotchView } from '../../lib/live';
  import Ring from './Ring.svelte';
  import Vinyl from './Vinyl.svelte';
  import PrivacyDot from './PrivacyDot.svelte';
  import type { PrivacyState } from '../../lib/privacy';

  interface Props {
    view: NotchView;
    width?: number;
    onopen: (target: NotchTarget) => void;
    onhover: (target: NotchTarget | null) => void;
    /** Mikrofon ve kamera noktası; null: kullanım yok. */
    pv?: PrivacyState | null;
    onpv?: (inside: boolean) => void;
  }
  let { view, width = $bindable(0), onopen, onhover, pv = null, onpv }: Props = $props();
  const m = $derived(minimalView(view));
  const EYE = { idle: undefined, working: 'var(--st-working)', attention: 'var(--st-working)', done: 'var(--st-done)', error: 'var(--st-error)' } as const;
  const FRAME = { attention: 'var(--st-working)', done: 'var(--st-done)', error: 'var(--st-error)' } as const;
  const frame = $derived(m.state in FRAME ? FRAME[m.state as keyof typeof FRAME] : null);
</script>

<div class="notch">
  <div class="row" bind:clientWidth={width} role="presentation" onmouseleave={() => onhover(null)}>
    {#if m.music}
      {@const music = m.music}
      <button class="side" aria-label="Müzik" title={music.title} onclick={() => onopen(music)} onmouseenter={() => onhover(null)}>
        <!-- Çentikte plak dönmez (derin analiz 4-O2): hapta sürekli animasyon her karede yeniden çizim demek. -->
        <Vinyl playing={false} size={10} />
      </button>
    {/if}
    <div class="z" class:pvd={pv} class:framed={frame !== null} style:--k={frame} role="presentation" onmouseenter={() => onhover('idle')}>
      <button class="hit" onclick={() => onopen(m.target)} onmouseenter={() => onhover('idle')} aria-label="Adayı aç"></button>
      <span class="eyes"><Zody mood={m.state} size={26} bare eyeColor={EYE[m.state]} /></span>
      {#if pv}<button class="pv" onclick={() => onopen(m.target)} onmouseenter={() => onpv?.(true)} onmouseleave={() => onpv?.(false)}><PrivacyDot tone={pv} /></button>{/if}
    </div>
    {#if m.timer}
      {@const timer = m.timer}
      <button class="side" aria-label={timer.kind === 'mode' ? 'Mod' : 'Zodymetre'} title={timer.title} onclick={() => onopen(timer)} onmouseenter={() => onhover(null)}>
        <span class="tmr">
          <Ring ratio={timer.ratio ?? 0} size={10} stroke={2} color={timer.color || 'var(--accent)'} />
          {#if timer.running !== false}<i class="hand"></i>{/if}
        </span>
      </button>
    {/if}
  </div>
</div>

<style>
  .notch {
    position: relative;
    width: 100%;
    height: 100%;
    display: flex;
    justify-content: center;
  }
  .row {
    width: max-content;
    height: 100%;
    display: flex;
    align-items: flex-start;
    gap: 4px;
  }
  /* Zody: boştaki hapla aynı boy (27×15). */
  .z {
    position: relative;
    width: 27px;
    height: 15px;
    display: grid;
    place-items: center;
    background: var(--island);
    border-radius: calc(8px * var(--top-r, 0)) calc(8px * var(--top-r, 0)) 8px 8px;
    box-shadow: 0 0 0 1px var(--wa-5);
  }
  /* Mikrofon/kamera noktası gözlerin sağında; Zody nokta kadar genişler. */
  .z.pvd {
    width: 37px;
    grid-template-columns: 26px 11px;
  }
  .pv {
    position: relative;
    z-index: 2;
    align-self: stretch;
    display: grid;
    place-items: center;
    padding: 0 5px 0 0;
    border: 0;
    background: none;
    cursor: pointer;
  }
  .pv :global(*) {
    pointer-events: none;
  }
  /* Onay/bitti çerçevesi: durağan ince çizgi, bir kez belirir. */
  .z::after {
    content: '';
    position: absolute;
    inset: 0;
    border-radius: inherit;
    box-shadow: inset 0 0 0 1.25px var(--k, transparent);
    opacity: 0;
    transition: opacity 0.25s;
    pointer-events: none;
  }
  .z.framed::after {
    opacity: 1;
  }
  .hit {
    position: absolute;
    inset: 0;
    border: 0;
    padding: 0;
    background: none;
    cursor: pointer;
    z-index: 1;
  }
  .eyes {
    display: grid;
    place-items: center;
    width: 26px;
    height: 26px;
    flex: none;
    margin-top: -3px;
    pointer-events: none;
  }
  /* Yan çentikler: Zody'den küçük, aynı siyah; gelince bir kez yukarıdan iner. */
  .side {
    width: 21px;
    height: 13px;
    display: grid;
    place-items: center;
    padding: 0;
    border: 0;
    cursor: pointer;
    background: var(--island);
    border-radius: calc(7px * var(--top-r, 0)) calc(7px * var(--top-r, 0)) 7px 7px;
    box-shadow: 0 0 0 1px var(--wa-5);
    transform-origin: 50% 0;
    animation: frame-in 0.22s var(--ease, ease-out);
  }
  .tmr {
    position: relative;
    width: 10px;
    height: 10px;
    display: grid;
    place-items: center;
  }
  .hand {
    position: absolute;
    left: 50%;
    top: 1.5px;
    width: 1px;
    height: 3.5px;
    margin-left: -0.5px;
    background: var(--text);
    border-radius: 1px;
    transform-origin: 50% 3.5px;
    animation: tick 60s steps(60) infinite;
  }
  @keyframes tick {
    to {
      transform: rotate(360deg);
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .side,
    .hand {
      animation: none;
    }
  }
</style>
