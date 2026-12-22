<script lang="ts">
  // Senkron şarkı sözleri (L1): Müzik ayrıntısının sağ sütununda "Sözler". Sözler şarkı değişince bir kez
  // istenir (Rust `music_lyrics`, LRCLIB, bellekte önbellek). O anki satır ortada büyük, öncekiler ve
  // sonrakiler soluk; kayma yalnız transform/opacity ile. Zamanlayıcı yalnız çalarken ve bir sonraki
  // satırın başına kurulur; durunca hiç iş yok. `features.lyrics` kapalıyken ağa çıkılmaz, yalnız açma kartı.
  import { untrack } from 'svelte';
  import { lineAt, msUntilNext, plainLines, positionAt, trackKey } from '../../lib/lyrics';
  import { dropLyrics, ensureLyrics, lyricsNow } from '../../lib/lyrics-store.svelte';
  import { data, musicSeek, saveSettings } from '../../lib/store.svelte';
  import type { NowPlaying } from '../../lib/types';

  // compact: Müzik ekranının sol sütununda, başlık ile kontroller arasındaki ince şerit (kutu/Kapat yok, tekerlekle gezilir).
  let { music, compact = false }: { music: NowPlaying | null; compact?: boolean } = $props();

  const enabled = $derived(data.settings.features.lyrics === true);
  const key = $derived(music?.title ? trackKey(music) : null);

  // İstek ortak depoda (lib/lyrics-store): Müzik ekranı da aynı sözlere bakıp hangi sekmeyle açılacağını seçer.
  const lyrics = $derived(key !== null && lyricsNow.key === key ? lyricsNow.lyrics : null);
  const failed = $derived(key !== null && lyricsNow.key === key && lyricsNow.failed);
  let saving = $state(false);

  // Şarkı değişince (ya da özellik açılınca) bir istek; geç gelen eski yanıt yok sayılır.
  $effect(() => {
    const k = key;
    const on = enabled;
    untrack(() => {
      if (!on) dropLyrics();
      else if (k && music) ensureLyrics(music);
    });
  });

  function retry() {
    if (key && music) ensureLyrics(music, true);
  }

  async function setEnabled(on: boolean) {
    if (saving) return;
    saving = true;
    const next = $state.snapshot(data.settings);
    next.features.lyrics = on;
    await saveSettings(next);
    saving = false;
  }

  // O anki satır: konum son ölçümden ileri sayılır; `now` yalnız bir sonraki satırın başında güncellenir.
  let now = $state(Date.now());
  const synced = $derived(lyrics?.kind === 'synced' ? lyrics.lines : null);
  const index = $derived(synced && music ? lineAt(synced, positionAt(music, now)) : -1);
  $effect(() => {
    if (!synced || !music?.playing) return;
    const wait = msUntilNext(synced, positionAt(music, now));
    if (wait === null) return;
    // Uzun enstrümantal arada bile dakikada bir uyanıp konumu tazeler (sarma olayı kaçarsa).
    const timer = setTimeout(() => (now = Date.now()), Math.min(wait + 30, 60_000));
    return () => clearTimeout(timer);
  });
  // Konum olayı (sarma, duraklatma) gelince saat tazelenir: tahmin yeni ölçümden başlar.
  $effect(() => {
    void music?.updatedAt;
    void music?.positionMs;
    untrack(() => (now = Date.now()));
  });

  // Kaydırma: o anki satırın ortası kutunun ortasına gelir (yalnız transform).
  let box: HTMLElement | undefined = $state();
  let list: HTMLElement | undefined = $state();
  let base = $state(0);
  // Tekerlekle gezinme: o anki satırdan sapma (px). 4 sn dokunulmazsa kendiliğinden geri döner.
  let off = $state(0);
  let offTimer: ReturnType<typeof setTimeout> | undefined;
  const shift = $derived(base + off);
  function shiftFor(i: number): number {
    const el = list?.children[i] as HTMLElement | undefined;
    return box && el ? box.clientHeight / 2 - (el.offsetTop + el.offsetHeight / 2) : 0;
  }
  $effect(() => {
    const i = Math.max(0, index);
    if (!box || !list || !synced) return;
    base = shiftFor(i);
  });
  function onwheel(event: WheelEvent) {
    if (!synced || event.deltaY === 0) return;
    event.preventDefault();
    const next = Math.min(shiftFor(0), Math.max(shiftFor(synced.length - 1), base + off - event.deltaY));
    off = next - base;
    clearTimeout(offTimer);
    offTimer = setTimeout(() => (off = 0), 4000);
  }
  $effect(() => {
    void key;
    untrack(() => (off = 0));
  });
  $effect(() => () => clearTimeout(offTimer));
</script>

<div class="lyr" class:compact>
  {#if !enabled}
    <div class="intro">
      <b>Şarkı sözleri</b>
      <p>Çalan şarkının sözleri şarkıyla birlikte akar. Açınca ağa yalnız şarkı adı, sanatçı ve süre gider (lrclib.net); sözler diske yazılmaz.</p>
      <button class="cta" disabled={saving} onclick={() => setEnabled(true)}>Sözleri aç</button>
    </div>
  {:else if !music}
    <p class="msg">Şu an çalan bir şey yok.</p>
  {:else if failed}
    <p class="msg">Sözlere ulaşılamadı. <button class="link" onclick={retry}>Yeniden dene</button></p>
  {:else if !lyrics}
    <p class="msg dim">Sözler aranıyor…</p>
  {:else if lyrics.kind === 'synced'}
    <!-- data-scroll: tekerlek adanın seviyesini değil sözleri gezdirir. -->
    <div class="box" bind:this={box} data-scroll {onwheel}>
      <ol class="lines" bind:this={list} style:transform="translateY({shift}px)">
        {#each lyrics.lines as line, i (i)}
          <li class:now={i === index} class:past={i < index}>
            {#if music.canSeek}
              <button onclick={() => musicSeek(line.atMs)} title="Buraya git">{line.text || '♪'}</button>
            {:else}
              <span>{line.text || '♪'}</span>
            {/if}
          </li>
        {/each}
      </ol>
    </div>
  {:else if lyrics.kind === 'plain'}
    <!-- data-scroll: tekerlek burada adanın seviyesini değil sözleri kaydırır. -->
    <div class="plain" data-scroll>
      {#each plainLines(lyrics.plain) as text, i (i)}
        <p class:gap={!text}>{text}</p>
      {/each}
    </div>
    <small class="note">Bu şarkının zaman damgalı sözü yok, düz metin.</small>
  {:else if lyrics.kind === 'instrumental'}
    <p class="msg">♪ Enstrümantal</p>
  {:else}
    <p class="msg">Bu şarkının sözü bulunamadı.</p>
  {/if}
  {#if enabled && !compact}
    <button class="off" disabled={saving} onclick={() => setEnabled(false)} title="Şarkı sözlerini kapat (ağa istek gitmez)">Kapat</button>
  {/if}
</div>

<style>
  .lyr {
    position: relative;
    height: 100%;
    min-height: 0;
    border-radius: 14px;
    background: var(--surface);
    border: 1px solid var(--line);
    overflow: hidden;
  }
  .intro {
    height: 100%;
    display: flex;
    flex-direction: column;
    justify-content: center;
    gap: 6px;
    padding: 12px 14px;
  }
  .intro b {
    font-size: var(--fs-12-5);
    font-weight: 600;
  }
  .intro p {
    margin: 0;
    font-size: var(--fs-11);
    color: var(--text-3);
    line-height: 1.4;
  }
  .cta {
    align-self: flex-start;
    margin-top: 4px;
    padding: 5px 12px;
    border-radius: 999px;
    font-size: var(--fs-11);
    font-weight: 600;
    background: var(--primary-bg);
    color: var(--primary-ink);
  }
  .cta:disabled,
  .off:disabled {
    opacity: 0.55;
  }
  .msg {
    height: 100%;
    margin: 0;
    display: grid;
    place-items: center;
    padding: 0 14px;
    text-align: center;
    font-size: var(--fs-12-5);
    color: var(--text-2);
  }
  .msg.dim {
    color: var(--text-3);
  }
  .link {
    color: var(--text);
    text-decoration: underline;
  }
  .box {
    height: 100%;
    overflow: hidden;
    /* Üst ve alt kenarda yumuşak solma. */
    mask-image: linear-gradient(transparent, #000 22%, #000 78%, transparent);
  }
  .lines {
    list-style: none;
    margin: 0;
    padding: 0 14px;
    will-change: transform;
    transition: transform 0.45s cubic-bezier(0.2, 0.7, 0.2, 1);
  }
  .lines li {
    padding: 3px 0;
    font-size: var(--fs-12-5);
    font-weight: 600;
    line-height: 1.3;
    color: var(--text);
    opacity: 0.38;
    transform-origin: left center;
    transition:
      opacity 0.35s ease,
      transform 0.35s ease;
  }
  .lines li.past {
    opacity: 0.22;
  }
  .lines li.now {
    opacity: 1;
    transform: scale(1.12);
  }
  .lines button,
  .lines span {
    display: block;
    width: calc(100% / 1.12);
    text-align: left;
    color: inherit;
    font: inherit;
    overflow-wrap: anywhere;
  }
  .lines button:hover {
    text-decoration: underline;
    text-decoration-color: var(--line-strong);
  }
  .plain {
    height: calc(100% - 20px);
    overflow-y: auto;
    padding: 10px 14px 0;
  }
  .plain p {
    margin: 0;
    font-size: var(--fs-12-5);
    line-height: 1.45;
    color: var(--text-2);
  }
  .plain p.gap {
    height: 8px;
  }
  .note {
    position: absolute;
    left: 14px;
    bottom: 4px;
    font-size: var(--fs-11);
    color: var(--text-3);
  }
  .off {
    position: absolute;
    right: 8px;
    bottom: 4px;
    font-size: var(--fs-11);
    color: var(--text-3);
    padding: 2px 6px;
    border-radius: 6px;
  }
  .off:hover {
    color: var(--text);
    background: var(--wa-4);
  }
  /* Sol sütun şeridi: çerçevesiz, dolgu yok; satırlar biraz küçük, düz metin kendi kaydırmasıyla. */
  .lyr.compact {
    background: none;
    border: 0;
    border-radius: 0;
  }
  .compact .lines {
    padding: 0 2px;
  }
  .compact .lines li {
    font-size: var(--fs-12);
  }
  .compact .plain {
    height: 100%;
    padding: 4px 2px;
    mask-image: linear-gradient(transparent, #000 12%, #000 88%, transparent);
  }
  .compact .note {
    display: none;
  }
  @media (prefers-reduced-motion: reduce) {
    .lines,
    .lines li {
      transition: none;
    }
  }
</style>
