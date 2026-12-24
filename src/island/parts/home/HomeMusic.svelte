<script lang="ts">
  // Karşılama › Müzik: kapak, ad, ince ilerleme çizgisi ve üç düğme. Sayaç yalnız parça ekrandayken ve çalarken işler.
  import { fadeText } from '../../../lib/fade-text';
  import { seconds, tickSeconds } from '../../../lib/seconds.svelte';
  import { data, musicControl } from '../../../lib/store.svelte';
  import type { NowPlaying } from '../../../lib/types';
  import Px from '../Px.svelte';

  let { music, onopen }: { music: NowPlaying | null; onopen: () => void } = $props();

  $effect(() => {
    if (music?.playing && music.durationMs > 0) return tickSeconds();
  });
  const progress = $derived.by(() => {
    if (!music || music.durationMs <= 0) return 0;
    const at = music.positionMs + (music.playing ? Math.max(0, seconds.now - music.updatedAt) : 0);
    return Math.min(1, at / music.durationMs);
  });
</script>

{#if music?.title}
  <button class="top" onclick={onopen} aria-label="Çalan: {music.title}">
    <span class="cover" aria-hidden="true">{#if data.artUrl}<img src={data.artUrl} alt="" draggable="false" />{/if}</span>
    <span class="tx">
      <span class="t" use:fadeText={music.title}>{music.title}</span>
      <span class="a">{music.artist || music.app}</span>
    </span>
  </button>
  <span class="line" aria-hidden="true"><i style:transform="scaleX({progress})"></i></span>
  <div class="ctl">
    <button aria-label="Önceki parça" disabled={!music.canPrev} onclick={() => musicControl('prev')}>
      <Px name="prev"><svg viewBox="0 0 16 16" aria-hidden="true"><rect x="3" y="3" width="2" height="10" rx="1" /><path d="M13 3.6v8.8a.6.6 0 0 1-.9.5L6 8.5a.6.6 0 0 1 0-1l6.1-4.4a.6.6 0 0 1 .9.5Z" /></svg></Px>
    </button>
    <button class="play" aria-label={music.playing ? 'Duraklat' : 'Oynat'} disabled={!music.canToggle} onclick={() => musicControl('toggle')}>
      <Px name={music.playing ? 'pause' : 'play'}><svg viewBox="0 0 16 16" aria-hidden="true">
        {#if music.playing}<rect x="4" y="3" width="3" height="10" rx="1" /><rect x="9" y="3" width="3" height="10" rx="1" />{:else}<path d="M5 3.5v9a.6.6 0 0 0 .9.5l7.2-4.5a.6.6 0 0 0 0-1L5.9 3a.6.6 0 0 0-.9.5Z" />{/if}
      </svg></Px>
    </button>
    <button aria-label="Sonraki parça" disabled={!music.canNext} onclick={() => musicControl('next')}>
      <Px name="next"><svg viewBox="0 0 16 16" aria-hidden="true"><rect x="11" y="3" width="2" height="10" rx="1" /><path d="M3 3.6v8.8a.6.6 0 0 0 .9.5L10 8.5a.6.6 0 0 0 0-1L3.9 3.1a.6.6 0 0 0-.9.5Z" /></svg></Px>
    </button>
  </div>
{:else}
  <button class="top" onclick={onopen}>
    <span class="cover quiet" aria-hidden="true"><Px name="music"><svg viewBox="0 0 24 24"><path d="M9 18V6l10-2v12" /><circle cx="6.5" cy="18" r="2.5" /><circle cx="16.5" cy="16" r="2.5" /></svg></Px></span>
    <span class="tx"><span class="t">Şu an sessiz</span><span class="a">Bir şarkı açınca burada</span></span>
  </button>
{/if}

<style>
  .top {
    display: flex;
    align-items: center;
    gap: 10px;
    min-width: 0;
    text-align: left;
  }
  .cover {
    flex: none;
    width: 46px;
    height: 46px;
    border-radius: 12px;
    overflow: hidden;
    display: grid;
    place-items: center;
    background: var(--cover-fallback);
    transition: transform var(--t-fast) var(--ease);
  }
  .top:hover .cover {
    transform: scale(1.04);
  }
  .cover.quiet {
    background: var(--surface-2);
    color: var(--text-3);
  }
  .cover svg {
    width: 20px;
    height: 20px;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.7;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
  .cover img {
    width: 100%;
    height: 100%;
    object-fit: cover;
    display: block;
  }
  .tx {
    min-width: 0;
    flex: 1;
    display: flex;
    flex-direction: column;
    gap: 1px;
  }
  .t {
    font-size: 13.5px;
    font-weight: 650;
    color: var(--text);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .a {
    font-size: var(--fs-11);
    color: var(--text-2);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .line {
    flex: none;
    margin-top: 9px;
    height: 3px;
    border-radius: 3px;
    background: var(--wa-10);
    overflow: hidden;
  }
  .line i {
    display: block;
    height: 100%;
    background: var(--st-music);
    transform-origin: left;
  }
  .ctl {
    margin-top: auto;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 6px;
  }
  .ctl button {
    width: 28px;
    height: 28px;
    display: grid;
    place-items: center;
    border-radius: 50%;
    color: var(--text-2);
    transition: transform var(--t-fast) var(--ease);
  }
  .ctl button:hover:not(:disabled) {
    color: var(--text);
    background: var(--surface-2);
  }
  .ctl button:active:not(:disabled) {
    transform: scale(0.9);
  }
  .ctl button:disabled {
    opacity: 0.35;
  }
  .ctl .play,
  .ctl .play:hover:not(:disabled) {
    background: var(--primary-bg);
    color: var(--primary-ink);
  }
  .ctl svg {
    width: 13px;
    height: 13px;
    fill: currentColor;
  }
</style>
