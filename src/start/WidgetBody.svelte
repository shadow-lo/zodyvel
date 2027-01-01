<script lang="ts">
  // Bir widget'ın içi: S tek bilgi, M kısa özet, L ayrıntı (design/baslat-menusu/baslat-widget.html). Veri data.svelte.ts'ten
  // gelir; kart veri gelmeden de çizilir.
  import { deg } from '../dock/flyout/widgets';
  import { usePixel } from '../lib/pixel-look';
  import Zody from '../mascot/Zody.svelte';
  import { conditionOf } from '../widgets/extra';
  import Key from './Key.svelte';
  import SkyIcon from './SkyIcon.svelte';
  import DayPart from './DayPart.svelte';
  import MusicPart from './MusicPart.svelte';
  import Bars from './Bars.svelte';
  import ChangesPart from './ChangesPart.svelte';
  import LimitPart from './LimitPart.svelte';
  import NotePart from './NotePart.svelte';
  import Ring from './Ring.svelte';
  import StartIcon from './StartIcon.svelte';
  import TimerPart from './TimerPart.svelte';
  import TodoPart from './TodoPart.svelte';
  import WorkPart from './WorkPart.svelte';
  import ZodyPart from './ZodyPart.svelte';
  import { changesCard, limitCard, systemBars, workCard } from './cards';
  import { musicControl, onIsland, toIsland, sd } from './data.svelte';
  import { dayLine, zodyLine, zodyShort, TONE, type Feeds } from './model';
  import { ledText } from './pixel-start';
  import type { Size, WidgetId } from './widgets';

  interface Props {
    id: WidgetId;
    size: Size;
    feeds: Feeds;
    onask: () => void;
  }
  let { id, size, feeds, onask }: Props = $props();

  const px = usePixel();
  const now = $derived(new Date(sd.now));
  const clock = $derived(now.toLocaleTimeString('tr-TR', { hour: '2-digit', minute: '2-digit' }));
  const weekday = $derived(now.toLocaleDateString('tr-TR', { weekday: 'long' }));
  const plan = $derived(id === 'calendar' ? dayLine(sd.today, { plans: true, todos: false }, now) : null);
  const zody = $derived(id === 'sessions' ? zodyLine(sd.agents, sd.now) : null);
  const open = $derived(sd.today?.todos.filter(t => !t.done).length ?? 0);
  const sky = $derived(sd.weather && conditionOf(sd.weather.code, sd.weather.isDay).label);

  const limit = $derived(id === 'limit' ? limitCard(sd.limits, sd.now) : null);
  const work = $derived(id === 'usage' && sd.work ? workCard(sd.work, now) : null);
  const changes = $derived(id === 'changes' && sd.changes ? changesCard(sd.changes) : null);
  const bars = $derived(id === 'system' ? systemBars(sd.load) : null);
  const ram = $derived(bars?.at(-1));

  /** Verisi daha gelmeyen ya da okunamayan karonun metni. */
  const wait = $derived.by((): { title: string; sub: string } => {
    if (id === 'limit') return sd.limits ? { title: 'Veri yok', sub: 'ilk oturumda gelir' } : { title: 'Bakılıyor', sub: 'kalan hak' };
    if (id === 'usage') return sd.work === false ? { title: 'Okunamadı', sub: 'bugünkü iş' } : { title: 'Bakılıyor', sub: 'bugünkü iş' };
    if (id === 'changes') return sd.changes === false ? { title: 'Okunamadı', sub: 'yerel depolar' } : { title: 'Bakılıyor', sub: 'yerel depolar' };
    return { title: 'Ölçülüyor', sub: 'CPU ve bellek' };
  });

  const mini = $derived.by((): { title: string; sub: string; go?: Parameters<typeof onIsland>[0] } => {
    switch (id) {
      case 'sessions':
        return { ...zodyShort(sd.agents, sd.now), go: 'ai' };
      case 'calendar':
        return { title: now.toLocaleDateString('tr-TR', { day: 'numeric', month: 'short' }), sub: plan ? `${plan.title}, ${plan.sub.toLocaleLowerCase('tr')}` : weekday, go: 'agenda' };
      case 'todos':
        return { title: open ? `${open} iş` : 'Tamam', sub: open ? 'yapılacak' : 'yapılacak iş yok', go: 'todos' };
      case 'music':
        return sd.music ? { title: sd.music.title || 'Bilinmeyen parça', sub: sd.music.artist || sd.music.app, go: 'music' } : { title: 'Müzik yok', sub: 'çalınca görünür', go: 'music' };
      case 'weather':
        return { title: deg(sd.weather?.temp), sub: sky ?? 'okunuyor' };
      case 'limit':
        return { ...(limit ?? wait), go: 'ai' };
      case 'usage':
        return { ...(work ?? wait), go: 'ai' };
      case 'changes':
        return { ...(changes ?? wait), go: 'github' };
      case 'system':
        return { ...(ram ? { title: `%${Math.round(ram.part * 100)}`, sub: 'bellek dolu' } : wait), go: 'pc' };
      // Kendi parçaları çizer.
      case 'timer':
      case 'note':
      case 'clock':
        return { title: clock, sub: weekday };
    }
  });
</script>

{#snippet cover(w: number)}
  <i class="cover" style:width="{w}px" style:height="{w}px">{#if sd.music && sd.artUrl}<img src={sd.artUrl} alt="" draggable="false" onerror={() => (sd.artUrl = null)} />{:else}<Key name="note" size={w / 2.4} />{/if}</i>
{/snippet}

{#snippet small()}
  <span class="g">
    {#if id === 'sessions'}<Zody mood={zody!.mood} size={36} />
    {:else if id === 'music'}{@render cover(32)}
    {:else if id === 'weather' && sd.weather}<SkyIcon at={sd.weather} size={22} />
    {:else if limit}<Ring part={limit.part} size={32} color={TONE[limit.tone]} />
    {:else if ram}<Ring part={ram.part} size={32} color={TONE[ram.tone]} />
    {:else}<StartIcon name={id} size={22} />{/if}
  </span>
  <b class="s-cut" {...ledText(!!px?.on, mini.title)}>{mini.title}</b>
  <small class="s-cut" title={mini.sub}>{mini.sub}</small>
{/snippet}

{#snippet state(line: { title: string; sub: string })}
  <div class="mid"><div class="s-head"><i class="cover pic"><StartIcon name={id} size={22} /></i><span><h3 class="s-cut">{line.title}</h3><small class="s-cut s-sub">{line.sub}</small></span></div></div>
{/snippet}

{#if id === 'timer'}<TimerPart {size} />
{:else if id === 'note' && size !== 'S'}<NotePart />
{:else if id === 'note'}
  <div class="mini"><span class="g"><StartIcon name="note" size={22} /></span><b class="s-cut">Not</b><small class="s-cut" title={sd.memo}>{sd.memo.split('\n')[0] || 'boş'}</small></div>
{:else if size === 'S'}
  {@const go = mini.go && !sd.closedTabs.has(mini.go) ? mini.go : undefined}
  {#if go}<button class="mini" data-nav onclick={() => onIsland(go)} title="Adada aç">{@render small()}</button>{:else}<div class="mini">{@render small()}</div>{/if}
{:else if id === 'sessions'}
  {#if size === 'L'}<ZodyPart {onask} />
  {:else}
    <div class="mid">
      <div class="s-head"><Zody mood={zody!.mood} size={46} /><span><h3 class="s-cut">{zody!.title}</h3><small class="s-cut s-sub" title={zody!.sub}>{zody!.sub}</small></span></div>
      {#if !sd.closedTabs.has('ai')}<button class="s-btn low" class:main={zody!.waiting} data-nav onclick={() => onIsland('ai')}>Adada gör</button>{/if}
    </div>
  {/if}
{:else if id === 'calendar'}
  {#if size === 'L'}<DayPart {feeds} />
  {:else}
    <button class="mid" data-nav {...toIsland('agenda')}>
      <span class="s-head"><strong {...ledText(!!px?.on, String(now.getDate()))}>{now.getDate()}</strong><span><b class="h s-cut">{now.toLocaleDateString('tr-TR', { month: 'long' })}, {weekday}</b><small class="s-cut s-sub">{plan ? `${plan.title}, ${plan.sub.toLocaleLowerCase('tr')}` : 'Yaklaşan plan yok'}</small></span></span>
    </button>
  {/if}
{:else if id === 'todos'}
  <TodoPart large={size === 'L'} />
{:else if id === 'music'}
  {#if size === 'L'}<MusicPart />
  {:else}
    <div class="mid">
      <div class="s-head">
        <button class="song" data-nav {...toIsland('music')}>{@render cover(52)}<span><b class="h s-cut">{mini.title}</b><small class="s-cut s-sub">{mini.sub}</small></span></button>
        {#if sd.music}<button class="play" data-nav disabled={!sd.music.canToggle} onclick={() => musicControl('toggle')} aria-label={sd.music.playing ? 'Duraklat' : 'Çal'}><Key name={sd.music.playing ? 'pause' : 'play'} /></button>{/if}
      </div>
    </div>
  {/if}
{:else if id === 'weather'}
  {@const w = sd.weather}
  <div class="mid" class:tall={size === 'L'}>
    <div class="s-head">
      <strong {...ledText(!!px?.on, deg(w?.temp))}>{deg(w?.temp)}</strong>
      <span><h3 class="s-cut">{sky ?? 'Hava okunuyor'}</h3>{#if w}<small class="s-cut s-sub">{size === 'L' ? `Hissedilen ${deg(w.feels)}` : `Bugün ${deg(w.min)} / ${deg(w.max)}`}</small>{/if}</span>
    </div>
    {#if size === 'L' && w}
      <small class="s-cut s-sub">{w.city}, bugün {deg(w.min)} / {deg(w.max)}</small>
      {#if w.hourly?.length}
        <div class="hours">{#each w.hourly.slice(1).filter((_, i) => i % 2 === 0).slice(0, 5) as h (h.time)}<span>{h.time.slice(11, 13)}<b>{deg(h.temp)}</b></span>{/each}</div>
      {/if}
    {/if}
  </div>
{:else if id === 'limit'}
  {#if limit}<LimitPart card={limit} large={size === 'L'} />{:else}{@render state(wait)}{/if}
{:else if id === 'usage'}
  {#if work}<WorkPart card={work} large={size === 'L'} />{:else}{@render state(wait)}{/if}
{:else if id === 'changes'}
  {#if changes?.rows.length}<ChangesPart card={changes} large={size === 'L'} />{:else}{@render state(changes ?? wait)}{/if}
{:else if id === 'system'}
  {#if bars}
    <button class="mid" class:tall={size === 'L'} data-nav {...toIsland('pc')}>
      {#if size === 'L'}<h3>Bilgisayar</h3><div class="end"><Bars rows={bars} /></div>
      {:else}<Bars rows={bars.filter(b => b.key === 'cpu' || b === ram)} />{/if}
    </button>
  {:else}{@render state(wait)}{/if}
{:else}
  <div class="mid clock" class:big={size === 'L'}><time {...ledText(!!px?.on, clock)}>{clock}</time>{#if size === 'L'}<h3 class="s-cut">{now.toLocaleDateString('tr-TR', { day: 'numeric', month: 'long' })} {weekday}</h3>{/if}</div>
{/if}

<style>
  .mini {
    flex: 1;
    min-width: 0;
    min-height: 0;
    display: flex;
    flex-direction: column;
    text-align: left;
    color: var(--text-2);
  }
  .mini .g {
    flex: none;
    height: 30px;
  }
  .mini b {
    max-width: 100%;
    margin-top: auto;
    color: var(--text);
    font-size: 19px;
    font-weight: 640;
    line-height: 1.15;
    letter-spacing: -0.025em;
    font-variant-numeric: tabular-nums;
  }
  .mini small {
    max-width: 100%;
    margin-top: 2px;
    font-size: 12px;
    line-height: 1.3;
  }
  .mini:is(button):hover small {
    color: var(--text);
  }
  .cover {
    flex: none;
    border-radius: 23%;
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
  .pic {
    width: 44px;
    height: 44px;
    color: var(--text);
  }
  .end {
    margin: auto 0 0;
  }
  .mid {
    flex: 1;
    width: 100%;
    min-width: 0;
    min-height: 0;
    display: flex;
    flex-direction: column;
    align-items: stretch;
    justify-content: center;
    gap: 9px;
    text-align: left;
  }
  .tall {
    justify-content: flex-start;
  }
  h3 {
    margin: 0;
    font-size: 15px;
    font-weight: 620;
    line-height: 1.3;
  }
  .h {
    color: var(--text);
    font-size: 15px;
    font-weight: 620;
    line-height: 1.3;
  }
  .low {
    align-self: flex-start;
    height: 28px;
  }
  strong {
    flex: none;
    font-size: 44px;
    font-weight: 640;
    line-height: 1;
    letter-spacing: -0.04em;
    font-variant-numeric: tabular-nums;
  }
  .song {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 13px;
    text-align: left;
  }
  .song > span {
    min-width: 0;
  }
  .play {
    flex: none;
    width: 36px;
    height: 36px;
    border-radius: 50%;
    display: grid;
    place-items: center;
    background: var(--text);
    color: var(--on-bright);
  }
  .play:hover {
    background: #fff;
  }
  .play:disabled {
    opacity: 0.35;
  }
  .hours {
    margin-top: auto;
    display: flex;
    justify-content: space-between;
    gap: 4px;
    color: var(--text-3);
    font-size: 12px;
    text-align: center;
  }
  .hours b {
    display: block;
    margin-top: 3px;
    color: var(--text);
    font-size: 13.5px;
    font-weight: 570;
  }
  time {
    margin-left: -3px;
    font-size: 62px;
    font-weight: 600;
    line-height: 1;
    letter-spacing: -0.045em;
    white-space: nowrap;
    font-variant-numeric: tabular-nums;
  }
  .big time {
    font-size: 72px;
  }
</style>
