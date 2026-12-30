<script lang="ts">
  // Takvim: tarih, hava, bu hafta ve sıradaki plan. Büyük takvim karosu; hava yalnız modülü açıksa yazar.
  import { deg } from '../dock/flyout/widgets';
  import { usePixel } from '../lib/pixel-look';
  import SkyIcon from './SkyIcon.svelte';
  import { ledText } from './pixel-start';
  import { onIsland, sd } from './data.svelte';
  import { dayLine, type Feeds } from './model';
  import { week } from './view';

  let { feeds }: { feeds: Feeds } = $props();
  const px = usePixel();
  const now = $derived(new Date(sd.now));
  const line = $derived(dayLine(sd.today, { plans: true, todos: false }, now));
  const date = $derived(now.toLocaleDateString('tr-TR', { day: 'numeric', month: 'long' }));
</script>

<div class="s-head">
  <span><h3>{date}</h3><small class="s-cut s-sub">{now.toLocaleDateString('tr-TR', { weekday: 'long' })}</small></span>
  {#if feeds.weather && sd.weather}<em><SkyIcon at={sd.weather} size={18} /><span {...ledText(!!px?.on, deg(sd.weather.temp))}>{deg(sd.weather.temp)}</span></em>{/if}
</div>
<div class="week">
  {#each ['Pt', 'Sa', 'Ça', 'Pe', 'Cu', 'Ct', 'Pz'] as d, i (i)}<span>{d}</span>{/each}
  {#each week(now) as d (d.day)}<b class:today={d.today}>{d.day}</b>{/each}
</div>
{#if line}
  <button class="next" data-nav onclick={() => onIsland(line.go)} title="Adada aç"><i></i><span><b class="s-cut">{line.title}</b><small class="s-cut">{line.sub}</small></span></button>
{/if}

<style>
  em {
    flex: none;
    display: flex;
    align-items: center;
    gap: 6px;
    color: var(--text-2);
    font-size: 13px;
    font-style: normal;
  }
  .week {
    margin-top: 12px;
    display: grid;
    grid-template-columns: repeat(7, 1fr);
    gap: 3px 0;
    text-align: center;
    font-size: 11.5px;
    color: var(--text-3);
  }
  .week b {
    width: 28px;
    height: 28px;
    margin: auto;
    border-radius: 9px;
    display: grid;
    place-items: center;
    font-size: 13px;
    font-weight: 500;
    color: var(--text);
  }
  .week .today {
    background: var(--accent);
    color: var(--on-accent);
    font-weight: 700;
  }
  .next {
    width: 100%;
    min-width: 0;
    margin-top: auto;
    padding: 8px 0 0;
    display: flex;
    align-items: center;
    gap: 10px;
    text-align: left;
    color: var(--text-2);
    font-size: 12.5px;
  }
  .next i {
    flex: none;
    width: 3px;
    height: 30px;
    border-radius: 2px;
    background: var(--accent);
  }
  .next span {
    min-width: 0;
  }
  .next b {
    font-size: 13px;
    font-weight: 570;
    color: var(--text);
  }
  .next:hover small {
    color: var(--text);
  }
</style>
