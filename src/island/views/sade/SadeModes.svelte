<script lang="ts">
  // Sade › Modlar: ilk dört mod; biri açıkken kalan süresi ve Bitir. Mod düzenleme Sekmeler'de.
  import './sade.css';
  import { clockText } from '../../../lib/clock-cards';
  import { seconds, tickSeconds } from '../../../lib/seconds.svelte';
  import { todayApply, type IslandContext } from '../../../lib/store.svelte';
  import { hhmm, minutesText, modeLeft } from '../../../lib/today';
  import ModeGlyph from '../../parts/ModeGlyph.svelte';
  import Ring from '../../parts/Ring.svelte';
  import SadeEmpty from './SadeEmpty.svelte';

  let { ctx }: { ctx: IslandContext } = $props();
  const run = $derived(ctx.modeRun);
  const ticking = $derived(Boolean(run && run.endsAt !== null));
  $effect(() => {
    if (ticking) return tickSeconds();
  });
  const left = $derived(run ? modeLeft(run, ticking ? seconds.now : Date.now()) : null);
  let error = $state<string | null>(null);
</script>

<div class="sd">
  {#if run && ctx.modeDef}
    {@const d = ctx.modeDef}
    <div class="on">
      <span class="ring"><Ring ratio={left === null ? 1 : left / (run.minutes * 60_000)} size={78} stroke={5} color={d.color} />
        {#if left === null}<span class="ic"><ModeGlyph icon={d.icon} color={d.color} size={40} /></span>{:else}<span>{clockText(left)}</span>{/if}
      </span>
      <span class="txt"><b class="cut">{`${d.name} modu açık`}</b><span class="t">{run.minutes <= 0 ? 'Süresiz' : run.endsAt === null ? 'Duraklatıldı' : `${hhmm(new Date(run.endsAt))}'de biter`}</span></span>
      <button class="btn" onclick={async () => (error = await todayApply({ op: 'modeStop' }))}>Bitir</button>
    </div>
  {:else}
    {@const modes = (ctx.today?.modes ?? []).slice(0, 4)}
    {#if modes.length}
      <div class="panes two">
        {#each modes as d (d.id)}
          <button class="pane" style:--k={d.color} title="Başlat" onclick={async () => (error = await todayApply({ op: 'modeStart', id: d.id }))}>
            <ModeGlyph icon={d.icon} color={d.color} size={36} /><span class="txt"><b class="cut">{d.name}</b><span class="t cut">{minutesText(d.minutes)}</span></span>
          </button>
        {/each}
      </div>
    {:else}
      <SadeEmpty title="Mod yok." />
    {/if}
  {/if}
  {#if error}<p class="none err">{error}</p>{/if}
</div>

<style>
  .on {
    display: flex;
    align-items: center;
    gap: 16px;
  }
  .txt {
    flex: 1;
    min-width: 0;
    display: grid;
    gap: 3px;
  }
  .two {
    grid-auto-flow: row;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    grid-auto-rows: minmax(0, 58px);
    align-content: center;
  }
  .pane {
    padding: 0 12px;
    border-radius: 15px;
    display: flex;
    align-items: center;
    gap: 12px;
    background: color-mix(in srgb, var(--k) 9%, var(--surface));
  }
  .pane:hover {
    background: color-mix(in srgb, var(--k) 16%, var(--surface));
  }
  .pane .txt {
    gap: 1px;
  }
  .pane b {
    font-size: 13.5px;
  }
  .pane .t {
    font-size: 12px;
  }
</style>
