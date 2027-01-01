<script lang="ts">
  // Karşılama › Takvim: bu haftanın yedi günü (planlı günün altında nokta) ve sıradaki plan ya da iş.
  import { nextCard, weekStrip } from '../../../lib/home';
  import type { CalEvent, Todo } from '../../../lib/types';

  interface Props {
    now: number;
    /** Ajanda kapalıysa null. */
    events: CalEvent[] | null;
    /** Yapılacaklar kapalıysa null. */
    todos: readonly Todo[] | null;
    ontab: (tab: 'agenda' | 'todos') => void;
  }
  let { now, events, todos, ontab }: Props = $props();

  const week = $derived(weekStrip(new Date(now), events));
  const month = $derived(new Date(now).toLocaleDateString('tr-TR', { month: 'long' }));
  const next = $derived(nextCard({ now, events, todos }));
  const home = $derived(events ? ('agenda' as const) : ('todos' as const));
</script>

<button class="week" onclick={() => ontab(home)} aria-label={events ? 'Ajandayı aç' : 'Yapılacakları aç'}>
  <span class="mon">{month}</span>
  <span class="days">
    {#each week as d (d.iso)}
      <span class="d" class:today={d.today} class:past={d.past}><small>{d.name}</small><b>{d.day}</b><i class:on={d.busy}></i></span>
    {/each}
  </span>
</button>
<button class="next" onclick={() => ontab(next?.go ?? home)}>
  {#if next}
    <i class="bar {next.tone}" aria-hidden="true"></i>
    <span class="tx"><span class="t" title={next.title}>{next.title}</span><span class="f">{next.foot}</span></span>
  {:else}
    <span class="tx"><span class="t calm">Bugün sakin</span><span class="f">{events ? 'Plan eklemek için dokun' : 'Açık iş yok'}</span></span>
  {/if}
</button>

<style>
  .week {
    display: flex;
    flex-direction: column;
    gap: 2px;
    text-align: left;
  }
  .mon {
    font-size: var(--fs-11);
    font-weight: 650;
    color: var(--text-2);
    text-transform: capitalize;
  }
  .days {
    display: grid;
    grid-template-columns: repeat(7, 1fr);
  }
  .d {
    display: flex;
    flex-direction: column;
    align-items: center;
    font-variant-numeric: tabular-nums;
    color: var(--text);
  }
  .d small {
    font-size: 9.5px;
    line-height: 1.2;
    color: var(--text-3);
  }
  .d b {
    width: 21px;
    height: 21px;
    display: grid;
    place-items: center;
    border-radius: 8px;
    font-size: 11.5px;
    font-weight: 600;
  }
  .past b {
    color: var(--text-3);
  }
  .today b {
    background: var(--primary-bg);
    color: var(--primary-ink);
  }
  .d i {
    margin-top: 2px;
    width: 4px;
    height: 4px;
    border-radius: 50%;
  }
  .d i.on {
    background: var(--accent);
  }
  .next {
    margin-top: auto;
    display: flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
    text-align: left;
  }
  .bar {
    flex: none;
    width: 3px;
    height: 26px;
    border-radius: 3px;
    background: var(--accent);
  }
  .bar.todo {
    background: var(--text-3);
  }
  .tx {
    min-width: 0;
    display: flex;
    flex-direction: column;
  }
  .t {
    font-size: 12px;
    line-height: 1.25;
    font-weight: 600;
    color: var(--text);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .calm {
    color: var(--text-2);
  }
  .f {
    font-size: 10.5px;
    line-height: 1.25;
    color: var(--text-3);
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .next:hover .t,
  .week:hover .mon {
    color: var(--accent);
  }
</style>
