<script lang="ts">
  import { onMount, untrack } from 'svelte';
  import { on, send } from '../../../lib/ipc';
  import { usePixel } from '../../../lib/pixel-look';
  import { wd } from '../../../widgets/data-core.svelte';
  import { systemWidget } from '../../../widgets/model';
  import { areaPath, CPU_KEEP } from '../../tile-view';
  import Num from './Num.svelte';

  let { cards }: { cards: boolean } = $props();
  const px = usePixel();
  const rows = $derived(systemWidget(wd.load));
  let cpu = $state<number[]>([]);
  // Grafik dolu açılsın: karonun son bir dakikası Dock'tan bir kez istenir, sonrası buradaki ölçümle uzar.
  onMount(() => {
    const stop = on<number[]>('dock://cpu', past => {
      if (cpu.length <= 1 && Array.isArray(past)) cpu = [...past.filter(Number.isFinite), ...cpu].slice(-CPU_KEEP);
    });
    send('dock://cpu-ask');
    return stop;
  });
  $effect(() => {
    const load = wd.load;
    if (load) untrack(() => (cpu = [...cpu, load.cpu].slice(-CPU_KEEP)));
  });
</script>

{#snippet graph(top: number)}
  {@const g = areaPath(cpu, 300, 100, top)}
  {#if g}<path class="garea" d={g.area} /><path class="gline" d={g.line} />{/if}
{/snippet}

{#if !rows}
  <div class={cards ? 'card' : 'hero'}><b>Sistem</b><br /><small>Ölçülüyor</small></div>
{:else if cards}
  <div class="card">
    <div class="rowx between"><b>Son bir dakika</b><small>CPU</small></div>
    <svg class="plot" viewBox="0 0 300 100" preserveAspectRatio="none" aria-hidden="true">{@render graph(4)}</svg>
  </div>
  <div class="card slim">
    {#each rows as r (r.key)}
      <div class="met" class:hot={r.hot} title={r.sub}><span>{r.label}</span><div class="track"><i style:--f={r.pct / 100}></i></div><b class="tnum">{r.value}</b></div>
    {/each}
  </div>
{:else}
  <div class="hero chart0">
    <svg class="bgx" viewBox="0 0 300 100" preserveAspectRatio="none" aria-hidden="true">{@render graph(60)}</svg>
    <Num text={px?.on ? `${rows[0]!.pct}%` : rows[0]!.value} dot={8} big />
    <b class="gap8 line">CPU, son bir dakika</b>
  </div>
  {#each rows.slice(1) as r (r.key)}
    <div class="barrow" class:hot={r.hot} title={r.sub}><i style:--f={r.pct / 100}></i><span class="lab"><b>{r.label}</b>{#if r.key === 'ram' && r.sub}<small>{r.sub}</small>{/if}</span><b class="tnum">{r.value}</b></div>
  {/each}
{/if}
