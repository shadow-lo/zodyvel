<script lang="ts">
  // Z4 müzik şeridi: ilk açılan alanın ikinci bölümü (design/zody-tema.html "music"; md/ZODY_TEMA_PLANI.md §4 Z4).
  // Kapak, kenarda solan başlık, sanatçının yanında ekolayzer, ince ilerleme çizgisi, önceki/oynat/sonraki.
  // Ses: şeridin üzerinde tekerlek (durum ilk tekerlekte bir kez okunur, öncesinde IPC yok).
  // Akıcılık: yalnız transform/opacity. Ekolayzer yalnız çalarken ve Hareket=Tam iken döner; duraklatılınca
  // 0 kare. Saniye sayacı yalnız şerit ekrandayken ve çalarken (MusicCard ile aynı paylaşılan sayaç).
  import { fadeText } from '../../lib/fade-text';
  import { wheelLevel } from '../../lib/glance';
  import { seconds, tickSeconds } from '../../lib/seconds.svelte';
  import { data, musicControl, readControls, setVolume } from '../../lib/store.svelte';
  import type { NowPlaying } from '../../lib/types';
  import Px from './Px.svelte';

  let { music, onopen }: { music: NowPlaying; onopen: () => void } = $props();

  const now = $derived(seconds.now);
  $effect(() => {
    if (!music.playing || music.durationMs <= 0) return;
    return tickSeconds();
  });
  const progress = $derived.by(() => {
    if (music.durationMs <= 0) return 0;
    const at = music.positionMs + (music.playing ? Math.max(0, now - music.updatedAt) : 0);
    return Math.min(1, Math.max(0, at / music.durationMs));
  });

  // ---------- Ses (tekerlek) ----------
  // null: henüz okunmadı; false: bu makinede okunamadı (tekerlek bir şey yapmaz).
  let level = $state<number | null | false>(null);
  let shown = $state(false);
  let hideTimer: ReturnType<typeof setTimeout> | undefined;
  let reading = false;
  let sending = false;
  let pending: number | null = null;
  async function push(value: number) {
    if (sending) {
      pending = value;
      return;
    }
    sending = true;
    await setVolume({ level: value });
    sending = false;
    if (pending !== null) {
      const next = pending;
      pending = null;
      void push(next);
    }
  }
  async function onwheel(event: WheelEvent) {
    if (event.deltaY === 0) return;
    event.stopPropagation();
    if (level === null) {
      if (reading) return;
      reading = true;
      const ctl = await readControls();
      reading = false;
      level = ctl?.volume ? ctl.volume.level : false;
      if (level === false) return;
      if (ctl?.volume?.muted) void setVolume({ muted: false });
    }
    if (level === false) return;
    level = wheelLevel(level, event.deltaY);
    void push(level);
    // Ses rozeti kısa süre görünür, sonra ekolayzer/sanatçı geri gelir (tek seferlik zamanlayıcı).
    shown = true;
    clearTimeout(hideTimer);
    hideTimer = setTimeout(() => (shown = false), 1200);
  }
  $effect(() => () => clearTimeout(hideTimer));
</script>

<!-- data-scroll: tekerlek burada sekme/seviye değil ses düzeyini değiştirir. -->
<section class="strip" class:playing={music.playing} aria-label="Çalan müzik" data-scroll {onwheel}>
  <button class="open" onclick={onopen} title="Medya › Çalan" aria-label="Çalan müziği aç">
    <span class="cover">{#if data.artUrl}<img src={data.artUrl} alt="" draggable="false" />{/if}</span>
    <span class="info">
      <span class="ttl" use:fadeText={music.title}>{music.title}</span>
      <span class="art">
        {#if shown && typeof level === 'number'}
          <span class="vol">Ses %{level}</span>
        {:else}
          <span class="eq" aria-hidden="true"><i style="--i:0"></i><i style="--i:1"></i><i style="--i:2"></i><i style="--i:3"></i></span>
          <span class="who">{music.artist || music.app || (music.playing ? 'Çalıyor' : 'Duraklatıldı')}</span>
        {/if}
      </span>
      {#if music.durationMs > 0}
        <span class="prog"><i style:transform="scaleX({progress})"></i></span>
      {/if}
    </span>
  </button>
  <span class="ctl">
    <button class="ib" aria-label="Önceki" title={music.canPrev ? 'Önceki parça' : 'Bu uygulamada önceki parça yok'} disabled={!music.canPrev} onclick={() => musicControl('prev')}>
      <Px name="prev"><svg viewBox="0 0 16 16" aria-hidden="true"><rect x="3" y="3" width="2" height="10" rx="1" /><path d="M13 3.6v8.8a.6.6 0 0 1-.9.5L6 8.5a.6.6 0 0 1 0-1l6.1-4.4a.6.6 0 0 1 .9.5Z" /></svg></Px>
    </button>
    <button class="ib big" aria-label={music.playing ? 'Duraklat' : 'Oynat'} disabled={!music.canToggle} onclick={() => musicControl('toggle')}>
      {#if music.playing}
        <Px name="pause"><svg viewBox="0 0 16 16" aria-hidden="true"><rect x="4" y="3" width="3" height="10" rx="1" /><rect x="9" y="3" width="3" height="10" rx="1" /></svg></Px>
      {:else}
        <Px name="play"><svg viewBox="0 0 16 16" aria-hidden="true"><path d="M5 3.5v9a.6.6 0 0 0 .9.5l7.2-4.5a.6.6 0 0 0 0-1L5.9 3a.6.6 0 0 0-.9.5Z" /></svg></Px>
      {/if}
    </button>
    <button class="ib" aria-label="Sonraki" title={music.canNext ? 'Sonraki parça' : 'Bu uygulamada sonraki parça yok'} disabled={!music.canNext} onclick={() => musicControl('next')}>
      <Px name="next"><svg viewBox="0 0 16 16" aria-hidden="true"><rect x="11" y="3" width="2" height="10" rx="1" /><path d="M3 3.6v8.8a.6.6 0 0 0 .9.5L10 8.5a.6.6 0 0 0 0-1L3.9 3.1a.6.6 0 0 0-.9.5Z" /></svg></Px>
    </button>
  </span>
</section>

<style>
  .strip {
    flex: none;
    height: 56px;
    margin: 4px 0 4px;
    padding: 0 8px 0 7px;
    display: flex;
    align-items: center;
    gap: 10px;
    min-width: 0;
    border-radius: 16px;
    background: var(--wa-5);
    border: 1px solid var(--wa-6);
  }
  .open {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 11px;
    text-align: left;
  }
  .cover {
    flex: none;
    width: 42px;
    height: 42px;
    border-radius: 11px;
    overflow: hidden;
    background: var(--cover-fallback);
    transition: transform var(--t-fast) var(--ease);
  }
  .open:hover .cover {
    transform: scale(1.04);
  }
  .cover img {
    width: 100%;
    height: 100%;
    object-fit: cover;
    display: block;
  }
  .info {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
  }
  /* Eskiz: uzun başlık "…" yerine sağ kenarda yumuşakça söner (fadeText: yalnız taşarsa maske). */
  .ttl {
    font-size: var(--fs-13);
    font-weight: 600;
    color: var(--text);
    white-space: nowrap;
    overflow: hidden;
  }
  .art {
    margin-top: 1px;
    height: 16px;
    display: flex;
    align-items: center;
    gap: 7px;
    min-width: 0;
    font-size: var(--fs-12);
    color: var(--text-2);
  }
  .who {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .vol {
    font-variant-numeric: tabular-nums;
    color: var(--text);
    animation: z-roll var(--t-fast) var(--ease) both;
  }
  /* Ekolayzer: dört çubuk, yalnız transform. Duraklatılınca alçak ve soluk durur (animasyon yok). */
  .eq {
    flex: none;
    display: inline-flex;
    gap: 2px;
    align-items: flex-end;
    height: 10px;
  }
  .eq i {
    width: 2px;
    height: 10px;
    border-radius: 1px;
    background: var(--st-music);
    transform-origin: 50% 100%;
    transform: scaleY(0.18);
    transition: transform 0.3s ease, opacity 0.3s ease;
    opacity: 0.55;
  }
  .playing .eq i {
    opacity: 1;
    transform: scaleY(calc(0.45 + var(--i) * 0.15));
  }
  /* Çalarken sallanır (Ayarlar › Ada › Ses çubukları; Hareket Kapalıyken duruk), duraklatılınca düz çizgi. */
  :global(.island[data-eq='on']) .playing .eq i {
    animation: eq 900ms ease-in-out calc(var(--i) * -170ms) infinite alternate;
  }
  /* Görünmez ısıtma kopyasında (Island .warm) döngü hiç başlamaz. */
  :global(.island[data-eq='on'] .warm) .playing .eq i {
    animation: none;
  }
  @keyframes eq {
    from {
      transform: scaleY(0.25);
    }
    to {
      transform: scaleY(1);
    }
  }
  .prog {
    margin-top: 5px;
    height: 3px;
    border-radius: 3px;
    background: var(--wa-10);
    overflow: hidden;
  }
  .prog i {
    display: block;
    height: 100%;
    background: var(--text);
    transform-origin: 0 50%;
    transition: transform var(--t-base) linear;
  }
  .strip:not(.playing) .prog i {
    opacity: 0.5;
  }
  .ctl {
    flex: none;
    display: flex;
    align-items: center;
    gap: 2px;
  }
  .ib {
    width: 30px;
    height: 30px;
    display: grid;
    place-items: center;
    border-radius: 50%;
    color: var(--text-2);
  }
  .ib:hover:not(:disabled) {
    color: var(--text);
    background: var(--wa-8);
  }
  .ib:disabled {
    opacity: 0.35;
    cursor: default;
  }
  .ib svg {
    width: 13px;
    height: 13px;
    fill: currentColor;
  }
  .ib.big {
    width: 34px;
    height: 34px;
    margin: 0 2px;
    background: var(--primary-bg);
    color: var(--primary-ink);
  }
  .ib.big:hover:not(:disabled) {
    background: var(--primary-bg-hover);
    color: var(--primary-ink);
  }
  .ib.big svg {
    width: 14px;
    height: 14px;
  }
</style>
