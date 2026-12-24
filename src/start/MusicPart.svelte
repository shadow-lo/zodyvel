<script lang="ts">
  // Müzik: kapak, ad, konum ve üç düğme. Saniye saati yalnız çalarken ve menü açıkken işler; çubuk transform ile ilerler.
  import Key from './Key.svelte';
  import { seconds, tickSeconds } from '../lib/seconds.svelte';
  import { musicControl, onIsland, sd } from './data.svelte';
  import { progress } from './model';

  const music = $derived(sd.music);
  $effect(() => {
    if (music?.playing && music.durationMs > 0) return tickSeconds();
  });
  const at = $derived(music && progress(music, music.playing ? Math.max(seconds.now, music.updatedAt) : 0));
</script>

<button class="s-head song" data-nav onclick={() => onIsland('music')} title="Adada aç">
  <i class="cover">{#if music && sd.artUrl}<img src={sd.artUrl} alt="" draggable="false" onerror={() => (sd.artUrl = null)} />{:else}<Key name="note" size={24} />{/if}</i>
  <span>
    {#if music}<h3 class="s-cut">{music.title || 'Bilinmeyen parça'}</h3><small class="s-cut s-sub">{music.artist || music.app}</small>
    {:else}<h3>Müzik yok</h3><small class="s-cut s-sub">Çalınca burada görünür</small>{/if}
  </span>
</button>
{#if music}
  {#if at}
    <div class="bar"><i style:transform="scaleX({at.part})"></i></div>
    <div class="time"><span>{at.at}</span><span>{at.total}</span></div>
  {/if}
  <div class="keys">
    <button data-nav disabled={!music.canPrev} onclick={() => musicControl('prev')} aria-label="Önceki"><Key name="prev" /></button>
    <button class="main" data-nav disabled={!music.canToggle} onclick={() => musicControl('toggle')} aria-label={music.playing ? 'Duraklat' : 'Çal'}><Key name={music.playing ? 'pause' : 'play'} /></button>
    <button data-nav disabled={!music.canNext} onclick={() => musicControl('next')} aria-label="Sonraki"><Key name="next" /></button>
  </div>
{/if}

<style>
  .song {
    width: 100%;
    text-align: left;
  }
  .cover {
    flex: none;
    width: 60px;
    height: 60px;
    border-radius: 13px;
    overflow: hidden;
    display: grid;
    place-items: center;
    background: var(--surface-2);
    color: var(--text-3);
  }
  .cover img {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
  .bar {
    margin-top: 16px;
    height: 4px;
    border-radius: 2px;
    background: var(--surface-3);
    overflow: hidden;
  }
  .bar i {
    display: block;
    height: 100%;
    border-radius: 2px;
    background: var(--text);
    transform-origin: 0 0;
  }
  .time {
    margin-top: 5px;
    display: flex;
    justify-content: space-between;
    color: var(--text-2);
    font-size: 11.5px;
    font-variant-numeric: tabular-nums;
  }
  .keys {
    margin-top: auto;
    padding-top: 6px;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 6px;
  }
  .keys button {
    width: 36px;
    height: 36px;
    border-radius: 50%;
    display: grid;
    place-items: center;
    color: var(--text);
  }
  .keys button:hover {
    background: var(--surface-2);
  }
  .keys button:disabled {
    opacity: 0.35;
  }
  .keys .main {
    width: 42px;
    height: 42px;
    background: var(--text);
    color: var(--on-bright);
  }
  .keys .main:hover {
    background: #fff;
  }
</style>
