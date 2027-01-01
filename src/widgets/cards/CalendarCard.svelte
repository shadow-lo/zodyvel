<script lang="ts">
  // Takvim widget'ı: bugünün kalan planları; orta kartta haftanın şeridi, büyükte ay. Bugün plan kalmadıysa sıradaki
  // gösterilir. Veri saat kartıyla aynı `today_snapshot`; gün değişimi dakikalık tikten gelir. Dokununca Ajanda açılır.
  import Frame from '../Frame.svelte';
  import { WEEK } from '../../lib/home';
  import { calendarWidget } from '../model';
  import { toTab, wd } from '../data.svelte';

  const view = $derived(calendarWidget(wd.now, wd.todayOn ? (wd.today?.events ?? []) : []));
  const note = $derived(!wd.todayOn ? 'Ajanda kapalı.' : wd.today ? 'Yakında plan yok.' : wd.todayMissed ? 'Planlar okunamadı.' : 'Yükleniyor…');
  const rows = $derived(view.plans.length ? view.plans : view.soon ? [{ ...view.soon, length: '' }] : []);
</script>

<Frame id="calendar" meta="{view.day} {view.month.slice(0, 3)}, {view.weekday.slice(0, 3)}" tight open="agenda">
  <button type="button" class="week wide hit" {...toTab('agenda')} title={undefined} aria-label={wd.closedTabs.has('agenda') ? `${view.day} ${view.month}, ${view.weekday}` : `${view.day} ${view.month}, ${view.weekday}. Ajandayı aç`}>
    {#each view.week as d, i (d.date)}<span class:today={d.today} class:busy={d.busy}><small>{WEEK[i]}</small><b>{d.day}</b></span>{/each}
  </button>
  <div class="month wide">
    {#each WEEK as d, i (i)}<small>{d}</small>{/each}
    {#each view.cells as cell (cell.date)}
      <span class:today={cell.today} class:busy={cell.busy}>{cell.inside ? cell.day : ''}</span>
    {/each}
  </div>
  <div class="rows">
    <ul>
      {#each rows as plan (plan.id)}
        <li><button type="button" class="row hit" {...toTab('agenda')} title="{plan.time} {plan.title}"><b class="at" class:long={!view.plans.length}>{plan.time}</b><span class="cut">{plan.title}</span>{#if plan.length}<small class="wide">{plan.length}</small>{/if}</button></li>
      {:else}
        <li class="row"><small>{note}</small></li>
      {/each}
    </ul>
  </div>
</Frame>

<style>
  .rows {
    --row: 30px;
  }
  li + li {
    border-top: 1px solid var(--w-fill);
  }
  .row {
    font-variant-numeric: tabular-nums;
  }
  .at {
    flex: none;
    min-width: 38px;
  }
  .row small {
    flex: none;
  }
  .week {
    display: none;
    grid-template-columns: repeat(7, 1fr);
    gap: 4px;
  }
  .week span {
    position: relative;
    padding: 3px 0 7px;
    border-radius: 9px;
    background: var(--w-fill);
    text-align: center;
    font-variant-numeric: tabular-nums;
    line-height: 1.3;
  }
  .week small {
    font-size: 11px;
  }
  .week .today small {
    color: inherit;
  }
  .month {
    display: none;
    grid-template-columns: repeat(7, minmax(0, 1fr));
    text-align: center;
    font-size: 12.5px;
    font-variant-numeric: tabular-nums;
    line-height: 25px;
  }
  .month small {
    font-size: 11px;
    line-height: inherit;
  }
  .month span {
    position: relative;
    border-radius: 8px;
  }
  .today {
    background: var(--w-main) !important;
    color: var(--w-on);
    font-weight: 700;
  }
  .busy::after {
    content: '';
    position: absolute;
    left: 50%;
    bottom: 3px;
    width: 4px;
    height: 4px;
    margin-left: -2px;
    border-radius: 50%;
    background: var(--w-main);
  }
  .month .busy::after {
    bottom: 1px;
  }
  .today.busy::after {
    background: var(--w-on);
  }
  /* Orta: şerit tarihi zaten söyler, başlık gerekmez. */
  @container w (min-width: 260px) and (max-height: 249px) {
    :global(.widget.calendar h3) {
      display: none;
    }
    .week {
      display: grid;
    }
  }
  @container w (min-width: 260px) and (min-height: 250px) {
    .month {
      display: grid;
    }
    li:first-child {
      border-top: 1px solid var(--w-fill);
    }
  }
</style>
