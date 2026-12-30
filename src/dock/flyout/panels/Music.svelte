<script lang="ts">
  import Glyph from '../../../widgets/Glyph.svelte';
  import { musicControl, openPlayer, wd } from '../../../widgets/data-core.svelte';
  import { musicWidget } from '../../../widgets/model';
  import { call } from '../../../lib/ipc';
  import { trackAt, trackTime } from '../../panel-view';
  import Pix from '../Pix.svelte';
  import Ic from './Ic.svelte';

  let { cards, close }: { cards: boolean; close: () => void } = $props();
  const music = $derived(musicWidget(wd.music));
  const total = $derived(wd.music?.durationMs ?? 0);

  // Saniye tiki yalnız çalarken ve süre biliniyorken.
  let now = $state(Date.now());
  const ticking = $derived(!!music?.playing && total > 0);
  $effect(() => {
    if (!ticking) return;
    now = Date.now();
    const timer = setInterval(() => (now = Date.now()), 1000);
    return () => clearInterval(timer);
  });
  /** Sürüklerken gösterilen yer; bırakınca gönderilir. */
  let drag = $state<number | null>(null);
  const at = $derived(drag ?? (wd.music ? trackAt(wd.music, Math.max(now, wd.music.updatedAt)) : 0));
  function seek(to: number) {
    drag = null;
    if (!wd.music?.canSeek) return;
    // Yayın gelene kadar çubuk geri sıçramasın.
    now = Date.now();
    wd.music = { ...wd.music, positionMs: to, updatedAt: now };
    void call('music_seek', { positionMs: Math.round(to) });
  }
  function player() {
    openPlayer();
    close();
  }
</script>

{#snippet art(size: number)}
  {#if wd.artUrl}<img src={wd.artUrl} alt="" draggable="false" onerror={() => (wd.artUrl = null)} />{:else}<Pix name="note" box={size}><Glyph name="note" {size} /></Pix>{/if}
{/snippet}
{#snippet controls(big: boolean)}
  {#if music}
    {#if total > 0}
      <div class="seek">
        <div class="track"><i style:--f={at / total}></i></div>
        {#if wd.music?.canSeek}
          <input type="range" min="0" max={total} step="1000" value={at} aria-label="Şarkının yeri" aria-valuetext={trackTime(at)} oninput={e => (drag = Number(e.currentTarget.value))} onchange={e => seek(Number(e.currentTarget.value))} />
        {/if}
      </div>
      <div class="tm"><span>{trackTime(at)}</span><span>{trackTime(total)}</span></div>
    {/if}
    <div class="rowx keys" class:big>
      <button type="button" class="rd q" aria-label="Önceki" disabled={!music.canPrev} onclick={() => musicControl('prev')}><Ic name="prev" /></button>
      <button type="button" class="play" class:l={big} aria-label={music.playing ? 'Duraklat' : 'Oynat'} disabled={!music.canToggle} onclick={() => musicControl('toggle')}><Ic name={music.playing ? 'pause' : 'play'} size={big ? 20 : 15} /></button>
      <button type="button" class="rd q" aria-label="Sonraki" disabled={!music.canNext} onclick={() => musicControl('next')}><Ic name="next" /></button>
    </div>
  {/if}
{/snippet}

{#if cards}
  <div class="card">
    <div class="rowx">
      <button type="button" class="art0" disabled={!music} title="Çalan uygulamaya geç" aria-label="Çalan uygulamaya geç" onclick={player}>{@render art(30)}</button>
      <span class="grow">
        <b class="t15">{music?.title ?? 'Çalan yok'}</b>
        {#if music?.artist}<small>{music.artist}</small>{/if}
        {#if music?.app}<small>{music.app}</small>{/if}
      </span>
    </div>
    {@render controls(false)}
  </div>
{:else}
  <div class="hero cover" class:bare={!wd.artUrl}>
    <div class="bgx pic">{@render art(56)}</div>
    {#if wd.artUrl}<div class="bgx shade"></div>{/if}
    {#if music}<button type="button" class="over" title="Çalan uygulamaya geç" aria-label="Çalan uygulamaya geç" onclick={player}></button>{/if}
    <span class="grow name">
      <b>{music?.title ?? 'Çalan yok'}</b>
      {#if music?.artist || music?.app}<small>{music.artist || music.app}</small>{/if}
    </span>
  </div>
  <div class="pad">{@render controls(true)}</div>
{/if}
