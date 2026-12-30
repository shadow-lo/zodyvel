<script lang="ts">
  // Sade › Zodymetre: en çok üç halka; basınca başlar ya da duraklar. Kurmak ve düzenlemek Sekmeler'de.
  import './sade.css';
  import { clockText } from '../../../lib/clock-cards';
  import { seconds, tickSeconds } from '../../../lib/seconds.svelte';
  import { data, todayApply, type IslandContext } from '../../../lib/store.svelte';
  import { timerLeft } from '../../../lib/today';
  import SadeEmpty from './SadeEmpty.svelte';
  import SadeRing from './SadeRing.svelte';

  let { ctx }: { ctx: IslandContext } = $props();
  const running = $derived(ctx.meters.some(m => m.endsAt !== null));
  $effect(() => {
    if (running) return tickSeconds();
  });
  const now = $derived(running ? seconds.now : Math.max(data.minute, Date.now()));
  let error = $state<string | null>(null);
</script>

<div class="sd">
  {#if ctx.meters.length}
    <div class="panes">
      {#each ctx.meters.slice(0, 3) as m (m.id)}
        {@const on = m.endsAt !== null}
        {@const left = timerLeft(m, now)}
        <SadeRing ratio={left / (m.minutes * 60_000)} color={m.color || 'var(--accent)'} value={clockText(left)} name={m.name} label="{m.name} {on ? 'duraklat' : 'başlat'}" onclick={async () => (error = await todayApply({ op: on ? 'timerPause' : 'timerStart', id: m.id }))}>
          {#snippet icon()}<svg class="g" viewBox="0 0 24 24" aria-hidden="true"><path d={on ? 'M6 5h4v14H6zM14 5h4v14h-4z' : 'M7 4l13 8-13 8z'} /></svg>{/snippet}
        </SadeRing>
      {/each}
    </div>
    {#if error}<p class="none err cut">{error}</p>{/if}
  {:else}
    <SadeEmpty title="Kurulu Zodymetre yok." note="Zody'ye süreyi yazman yeter." />
  {/if}
</div>

<style>
  .g {
    flex: none;
    width: 11px;
    height: 11px;
  }
</style>
