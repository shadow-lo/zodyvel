<script lang="ts">
  import type { Snippet } from 'svelte';
  import { seconds, tickSeconds } from '../../lib/seconds.svelte';
  import { clock } from '../../lib/format';
  import { data, musicControl, musicFocus, musicSeek } from '../../lib/store.svelte';
  import type { NowPlaying } from '../../lib/types';
  import Vinyl from './Vinyl.svelte';
  import Px from './Px.svelte';

  interface Props {
    music: NowPlaying;
    /** large: büyük kapak · side: Medya tek sayfasının sol sütunu (R3) · bar: ince şerit */
    variant?: 'large' | 'side' | 'bar';
    /** Sanatçı ve uygulamanın yanında gösterilecek ek bilgi (ör. ses çıkışı). */
    extra?: string | null;
    /** Yalnız side: başlık ile çizgi/düğmeler arasındaki boşluğa konan içerik (şarkı sözleri). */
    lyrics?: Snippet;
  }
  let { music, variant = 'large', extra = null, lyrics }: Props = $props();

  const SKIP_MS = 10_000;

  // Uygulamalar konumu seyrek bildirir; çalarken son ölçümden ileri sayılır.
  // Sayaç yalnız kart ekrandayken ve müzik çalarken saniyede bir çalışır.
  const now = $derived(seconds.now);
  $effect(() => {
    if (!music.playing || music.durationMs <= 0) return;
    return tickSeconds();
  });
  const position = $derived(
    Math.min(music.durationMs, music.positionMs + (music.playing ? Math.max(0, now - music.updatedAt) : 0)),
  );

  // Sürüklerken gösterilen konum (0–1); bırakınca oraya gidilir.
  let scrub = $state<number | null>(null);
  const progress = $derived(scrub ?? (music.durationMs > 0 ? position / music.durationMs : 0));
  const shown = $derived(scrub === null ? position : scrub * music.durationMs);
  // Kapak boyu base.css'teki --art-large / --art-bar jetonlarından (Yeni görünümde biraz büyük).
  const art = $derived(variant === 'bar' ? 56 : variant === 'side' ? 84 : 168);
  // Sığmayan başlık: yalnız kartın üzerine gelince ölçülür ve (Yeni görünümde) yavaşça kayar; boşta iş yok.
  let titleEl: HTMLElement | undefined = $state();
  let overflow = $state(0);
  function measureTitle() {
    overflow = titleEl ? Math.max(0, titleEl.scrollWidth - titleEl.clientWidth) : 0;
  }
  // Z4: başlık değişince bir kez ölçülür ki uzun başlık "…" yerine sağ kenarda solsun (eskiz). Döngü yok.
  $effect(() => {
    void music.title;
    if (titleEl) requestAnimationFrame(measureTitle);
  });
  const goTitle = $derived(music.app ? `${music.app} penceresine geç` : 'Çalan uygulamaya geç');
  const subtitle = $derived([music.artist, music.app, extra].filter(Boolean).join(' · '));

  function fraction(event: PointerEvent): number {
    const box = (event.currentTarget as HTMLElement).getBoundingClientRect();
    return Math.min(1, Math.max(0, (event.clientX - box.left) / box.width));
  }
  function grab(event: PointerEvent) {
    if (!music.canSeek || event.button !== 0) return;
    (event.currentTarget as HTMLElement).setPointerCapture(event.pointerId);
    scrub = fraction(event);
  }
  function drag(event: PointerEvent) {
    if (scrub !== null) scrub = fraction(event);
  }
  function drop(event: PointerEvent) {
    if (scrub === null) return;
    const target = fraction(event) * music.durationMs;
    scrub = null;
    musicSeek(target);
  }
  const skip = (delta: number) => musicSeek(position + delta);
</script>

{#snippet buttons()}
  <div class="controls" data-no-open>
    <button class="skip" aria-label="10 saniye geri" title="10 sn geri" disabled={!music.canSeek} onclick={() => skip(-SKIP_MS)}>−10</button>
    <button aria-label="Önceki" title={music.canPrev ? 'Önceki parça' : 'Bu uygulamada önceki parça yok'} disabled={!music.canPrev} onclick={() => musicControl('prev')}>
      <Px name="prev"><svg viewBox="0 0 16 16" aria-hidden="true"><rect x="3" y="3" width="2" height="10" rx="1" /><path d="M13 3.6v8.8a.6.6 0 0 1-.9.5L6 8.5a.6.6 0 0 1 0-1l6.1-4.4a.6.6 0 0 1 .9.5Z" /></svg></Px>
    </button>
    <button class="play" aria-label={music.playing ? 'Duraklat' : 'Oynat'} disabled={!music.canToggle} onclick={() => musicControl('toggle')}>
      {#if music.playing}
        <Px name="pause"><svg viewBox="0 0 16 16" aria-hidden="true"><rect x="4" y="3" width="3" height="10" rx="1" /><rect x="9" y="3" width="3" height="10" rx="1" /></svg></Px>
      {:else}
        <Px name="play"><svg viewBox="0 0 16 16" aria-hidden="true"><path d="M5 3.5v9a.6.6 0 0 0 .9.5l7.2-4.5a.6.6 0 0 0 0-1L5.9 3a.6.6 0 0 0-.9.5Z" /></svg></Px>
      {/if}
    </button>
    <button aria-label="Sonraki" title={music.canNext ? 'Sonraki parça' : 'Bu uygulamada sonraki parça yok'} disabled={!music.canNext} onclick={() => musicControl('next')}>
      <Px name="next"><svg viewBox="0 0 16 16" aria-hidden="true"><rect x="11" y="3" width="2" height="10" rx="1" /><path d="M3 3.6v8.8a.6.6 0 0 0 .9.5L10 8.5a.6.6 0 0 0 0-1L3.9 3.1a.6.6 0 0 0-.9.5Z" /></svg></Px>
    </button>
    <button class="skip" aria-label="10 saniye ileri" title="10 sn ileri" disabled={!music.canSeek} onclick={() => skip(SKIP_MS)}>+10</button>
  </div>
{/snippet}

{#snippet timeline()}
  {#if music.durationMs > 0}
    <div class="seek">
      <span class="time">{clock(shown)}</span>
      <!-- Fare ile sürüklenir; ada odak almadığı için klavye yok (±10 düğmeleri var). -->
      <div
        class="track"
        class:playing={music.playing && scrub === null}
        class:seekable={music.canSeek}
        class:dragging={scrub !== null}
        data-no-open
        role="slider"
        tabindex="-1"
        aria-label="Konum"
        aria-valuemin={0}
        aria-valuemax={Math.round(music.durationMs / 1000)}
        aria-valuenow={Math.round(shown / 1000)}
        aria-disabled={!music.canSeek}
        title={music.canSeek ? undefined : 'Bu uygulama sarmaya izin vermiyor'}
        onpointerdown={grab}
        onpointermove={drag}
        onpointerup={drop}
        onpointercancel={() => (scrub = null)}
      >
        <span class="played" style:width="{progress * 100}%"><span class="wave"></span></span>
        <span class="knob" style:left="{progress * 100}%"></span>
      </div>
      <span class="time end">{clock(music.durationMs)}</span>
    </div>
  {/if}
{/snippet}

<section class="music {variant}" class:withlyr={variant === 'side' && !!lyrics} aria-label="Çalan müzik" onpointerenter={measureTitle}>
  <!-- Kapak ve başlık: tıklayınca medyanın çaldığı açık uygulamaya / sekmeye geçer (ayrı düğme yok). -->
  <button class="art go" title={goTitle} aria-label={goTitle} onclick={musicFocus}>
    {#if data.artUrl}
      <img src={data.artUrl} alt="" draggable="false" />
    {:else}
      <!-- Sade B: plak dönmez (sürekli animasyon yok). -->
      <Vinyl playing={false} size={Math.round(art * 0.62)} />
    {/if}
  </button>
  <div class="info">
    <div class="titles">
      <button
        class="title go"
        class:long={overflow > 0}
        title={`${music.title}\n${goTitle}`}
        bind:this={titleEl}
        onclick={musicFocus}
        style:--shift="-{overflow + 12}px"
        style:--run="{Math.max(2.5, overflow / 28)}s"><span class="run">{music.title}</span></button
      >
      <span class="artist">{#if variant !== 'bar'}<span class="eq" class:on={music.playing} aria-hidden="true"><i style="--i:0"></i><i style="--i:1"></i><i style="--i:2"></i><i style="--i:3"></i></span>{/if}{subtitle}</span>
    </div>
    {@render timeline()}
    {#if variant !== 'bar'}
      {@render buttons()}
    {/if}
  </div>
  {#if variant === 'bar'}
    {@render buttons()}
  {/if}
  {#if variant === 'side' && lyrics}
    <div class="lyr-slot" data-no-open>{@render lyrics()}</div>
  {/if}
</section>

<style>
  .music {
    display: flex;
    gap: 18px;
    align-items: center;
    min-width: 0;
  }
  .bar {
    gap: 14px;
  }
  .art {
    flex: none;
    width: var(--art-large);
    height: var(--art-large);
    border-radius: 12px;
    display: grid;
    place-items: center;
    overflow: hidden;
    background: var(--cover-fallback);
  }
  .large .art {
    width: 168px;
    height: 168px;
    border-radius: 20px;
    box-shadow: 0 18px 40px -12px var(--ka-70);
  }
  .large {
    gap: 26px;
  }
  .large .info {
    gap: 10px;
  }
  .large .title {
    font-size: 26px;
    font-weight: 700;
    letter-spacing: -0.02em;
  }
  .large .artist {
    font-size: var(--fs-14);
    margin-top: 2px;
  }
  .large .controls {
    justify-content: flex-start;
  }
  /* R3: Medya sol sütunu. Kapak + başlık üstte, çizgi ve düğmeler tam genişlikte altta (.info kutusu yok sayılır). */
  .side {
    display: grid;
    grid-template-columns: 84px minmax(0, 1fr);
    grid-template-areas: 'art titles' 'seek seek' 'ctl ctl';
    gap: 8px 14px;
  }
  .side .info {
    display: contents;
  }
  /* Sözler: kart sol sütunu doldurur; boşluk sözlere gider, çizgi ve düğmeler alta iner. */
  .side.withlyr {
    flex: 1;
    min-height: 0;
    grid-template-rows: auto minmax(0, 1fr) auto auto;
    grid-template-areas: 'art titles' 'lyr lyr' 'seek seek' 'ctl ctl';
  }
  .lyr-slot {
    grid-area: lyr;
    /* Kart ortalıyor; yuva kendi satırını doldurmazsa sözler kapağın ve düğmelerin üstüne taşar. */
    align-self: stretch;
    min-height: 0;
  }
  .side .art {
    grid-area: art;
    width: 84px;
    height: 84px;
    border-radius: 16px;
    box-shadow: 0 12px 28px -12px var(--ka-70);
  }
  .side .titles {
    grid-area: titles;
  }
  .side .title {
    font-size: 19px;
    font-weight: 700;
    letter-spacing: -0.015em;
  }
  .side .artist {
    font-size: var(--fs-12-5);
    margin-top: 3px;
  }
  .side .seek {
    grid-area: seek;
  }
  .side .controls {
    grid-area: ctl;
  }
  .side .controls .play {
    width: 40px;
    height: 40px;
    border-radius: 50%;
  }
  .side .controls .play svg {
    width: 16px;
    height: 16px;
  }
  .bar .art {
    width: var(--art-bar);
    height: var(--art-bar);
  }
  .art img {
    width: 100%;
    height: 100%;
    object-fit: cover;
    transition: opacity 0.15s ease;
  }
  /* Kapak ve başlık düğme: görünüş aynı, yalnız fareyle gelince belli olur. */
  .go {
    border: 0;
    padding: 0;
    font: inherit;
    color: inherit;
    text-align: left;
    cursor: pointer;
  }
  .title.go {
    background: none;
    min-width: 0;
  }
  .art.go:hover img {
    opacity: 0.82;
  }
  .title.go:hover .run {
    text-decoration: underline;
    text-decoration-color: var(--text-3);
    text-underline-offset: 3px;
  }
  .go:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 2px;
  }
  .info {
    flex: 1;
    min-width: 0;
    display: grid;
    gap: 4px;
  }
  .titles {
    display: flex;
    flex-direction: column;
    min-width: 0;
  }
  .title {
    font-weight: 600;
    font-size: var(--fs-16);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .bar .title {
    font-size: var(--fs-13-5);
  }
  .title.long {
    text-overflow: clip;
    mask-image: linear-gradient(90deg, #000 calc(100% - 22px), transparent);
  }
  /* Yeni görünüm: sığmayan başlık üzerine gelince kenarları solarak kayar (yalnız transform, yalnız hover). */
  :global(:root) .music:hover .title.long {
    text-overflow: clip;
    mask-image: linear-gradient(90deg, transparent, #000 6px, #000 calc(100% - 14px), transparent);
  }
  /* Boştayken satır içi (Klasik'teki "…" korunur); kayarken blok olur ki transform işlesin. */
  :global(:root) .music:hover .title.long .run {
    display: inline-block;
  }
  @media (prefers-reduced-motion: no-preference) {
    :global(:root) .music:hover .title.long .run {
      /* Bir kez gidip döner (sonsuz döngü yok, 4-O2); yeniden kaydırmak için fare çıkıp gelir. */
      animation: marquee var(--run) ease-in-out 0.5s 2 alternate;
    }
  }
  @keyframes marquee {
    0%,
    12% {
      transform: none;
    }
    88%,
    100% {
      transform: translateX(var(--shift));
    }
  }
  .artist {
    font-size: var(--fs-11-5);
    color: var(--text-2);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  /* Z4: sanatçının yanında ekolayzer (MusicStrip ile aynı dil). Çalarken döner (Ayarlar › Ada › Ses çubukları), duraklatılınca düz çizgiye iner. */
  .eq {
    display: inline-flex;
    gap: 2px;
    align-items: flex-end;
    height: 11px;
    margin-right: 8px;
    vertical-align: -1px;
  }
  .eq i {
    width: 2px;
    height: 11px;
    border-radius: 1px;
    background: var(--st-music);
    transform-origin: 50% 100%;
    transform: scaleY(0.18);
    transition: transform 0.3s ease, opacity 0.3s ease;
    opacity: 0.55;
  }
  .eq.on i {
    opacity: 1;
    transform: scaleY(calc(0.45 + var(--i) * 0.15));
  }
  :global(.island[data-eq='on']) .eq.on i {
    animation: card-eq 900ms ease-in-out calc(var(--i) * -170ms) infinite alternate;
  }
  :global(.island[data-eq='on'] .warm) .eq.on i {
    animation: none;
  }
  @keyframes card-eq {
    from {
      transform: scaleY(0.25);
    }
    to {
      transform: scaleY(1);
    }
  }
  .seek {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .time {
    font-size: var(--fs-10-5);
    color: var(--text-3);
    font-variant-numeric: tabular-nums;
    width: 30px;
    flex: none;
  }
  .time.end {
    text-align: right;
  }
  /* Görünen çizgi 2 px; tutma alanı 16 px yüksek. */
  .track {
    position: relative;
    flex: 1;
    height: 16px;
    background: linear-gradient(var(--surface-3), var(--surface-3)) center / 100% 2px no-repeat;
    touch-action: none;
  }
  .track.seekable {
    cursor: pointer;
  }
  .played {
    position: absolute;
    left: 0;
    top: 4px;
    height: 8px;
    overflow: hidden;
  }
  /* Sade B: dolu kısım düz beyaz çizgi; dalga ve akış animasyonu yok. */
  .wave {
    position: absolute;
    inset: 0;
    background: linear-gradient(var(--text), var(--text)) left center / 100% 2px no-repeat;
  }
  .knob {
    position: absolute;
    top: 50%;
    width: 8px;
    height: 8px;
    margin: -4px 0 0 -4px;
    border-radius: 50%;
    background: var(--knob);
    transition: transform var(--t-fast);
  }
  .track.seekable:hover .knob,
  .dragging .knob {
    transform: scale(1.5);
  }
  .track:not(.seekable) .knob {
    background: var(--text-3);
  }
  .controls {
    display: flex;
    justify-content: center;
    align-items: center;
    gap: 6px;
  }
  .controls button {
    width: 28px;
    height: 28px;
    display: grid;
    place-items: center;
    border-radius: 8px;
    color: var(--text-2);
  }
  .controls button:hover:not(:disabled) {
    color: var(--text);
    background: var(--surface-2);
  }
  .controls button:disabled {
    opacity: 0.35;
    cursor: default;
  }
  .controls svg {
    width: 14px;
    height: 14px;
    fill: currentColor;
  }
  .controls .skip {
    width: 34px;
    font-size: var(--fs-10-5);
    font-weight: 700;
    font-variant-numeric: tabular-nums;
  }
  .controls .play {
    width: 42px;
    margin: 0 4px;
    background: var(--primary-bg);
    color: var(--primary-ink);
  }
  .controls .play:hover:not(:disabled) {
    color: var(--primary-ink);
    background: var(--primary-bg-hover);
  }
  .large .controls .play {
    width: 46px;
    height: 46px;
    border-radius: 50%;
  }
  .large .controls .play svg {
    width: 18px;
    height: 18px;
  }
  .bar .controls {
    flex: none;
  }
</style>
