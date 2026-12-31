<script lang="ts">
  // Sade › Müzik: kapak, ad, sanatçı, ilerleme ve üç düğme. Saniyelik sayaç yalnız çalarken ve bu ekran açıkken.
  import './sade.css';
  import { clock } from '../../../lib/format';
  import { seconds, tickSeconds } from '../../../lib/seconds.svelte';
  import { data, musicControl, type IslandContext } from '../../../lib/store.svelte';
  import TabIcon from '../../parts/TabIcon.svelte';
  import SadeEmpty from './SadeEmpty.svelte';

  let { ctx }: { ctx: IslandContext } = $props();
  const m = $derived(ctx.music);
  const ticking = $derived(Boolean(m?.playing && m.durationMs > 0));
  $effect(() => {
    if (ticking) return tickSeconds();
  });
  const at = $derived(m ? Math.min(m.durationMs, m.positionMs + (m.playing ? Math.max(0, seconds.now - m.updatedAt) : 0)) : 0);
</script>

<div class="sd">
  {#if m}
    <div class="now">
      <span class="art">{#if data.artUrl}<img src={data.artUrl} alt="" />{:else}<TabIcon name="music" />{/if}</span>
      <div class="txt">
        <b class="cut">{m.title}</b>
        <span class="cut">{m.artist}</span>
        {#if m.durationMs > 0}
          <div class="line"><span class="t">{clock(at)}</span><span class="bar"><i style:transform="scaleX({at / m.durationMs})"></i></span><span class="t">{clock(m.durationMs)}</span></div>
        {/if}
        <div class="acts">
          <button class="btn round" aria-label="Önceki" disabled={!m.canPrev} onclick={() => musicControl('prev')}><svg class="g" viewBox="0 0 24 24"><path d="M5 5h2.4v14H5zM19 5L9 12l10 7z" /></svg></button>
          <button class="btn round play" aria-label={m.playing ? 'Duraklat' : 'Oynat'} disabled={!m.canToggle} onclick={() => musicControl('toggle')}>
            <svg class="g" viewBox="0 0 24 24"><path d={m.playing ? 'M6 5h4v14H6zM14 5h4v14h-4z' : 'M7 4l13 8-13 8z'} /></svg>
          </button>
          <button class="btn round" aria-label="Sonraki" disabled={!m.canNext} onclick={() => musicControl('next')}><svg class="g" viewBox="0 0 24 24"><path d="M16.6 5H19v14h-2.4zM5 5l10 7-10 7z" /></svg></button>
        </div>
      </div>
    </div>
  {:else}
    <SadeEmpty who="music" title="Şu an bir şey çalmıyor." note="Şarkı başlayınca burada görünür." />
  {/if}
</div>

<style>
  .now {
    display: flex;
    align-items: center;
    gap: 18px;
  }
  .art {
    flex: none;
    width: 104px;
    height: 104px;
    border-radius: 18px;
    overflow: hidden;
    display: grid;
    place-items: center;
    color: var(--text-3);
    background: var(--surface-2);
    box-shadow: 0 6px 18px rgb(0 0 0 / 0.35);
  }
  .art img {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
  .art :global(svg) {
    width: 34px;
    height: 34px;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.6;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
  .txt {
    flex: 1;
    min-width: 0;
    display: grid;
    gap: 2px;
    font-size: 12.5px;
    color: var(--text-2);
  }
  .txt b {
    font-size: 17px;
    font-weight: 650;
    line-height: 22px;
  }
  .line {
    margin-top: 9px;
    display: flex;
    align-items: center;
    gap: 9px;
    --c: var(--cover, var(--coral));
  }
  .line .t {
    font-size: 12px;
  }
  .bar {
    flex: 1;
  }
  .acts {
    margin-top: 8px;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 12px;
  }
  .acts .btn {
    border-radius: 50%;
  }
  .acts .play {
    width: 38px;
    height: 38px;
    color: #14161d;
    background: var(--text);
  }
  .play:hover {
    opacity: 0.9;
  }
</style>
