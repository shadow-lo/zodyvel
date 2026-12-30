<script lang="ts">
  import { MAX_METERS } from '../../../lib/today';
  import { todayOp, wd } from '../../../widgets/data-core.svelte';
  import { timerWidget, type TimerWidget } from '../../../widgets/model';
  import Ic from './Ic.svelte';
  import Num from './Num.svelte';

  let { cards }: { cards: boolean } = $props();
  const MINUTES = [15, 25, 45];
  const meters = $derived(wd.today?.meters ?? []);

  // Saniye tiki yalnız bir sayaç çalışırken.
  let now = $state(Date.now());
  const running = $derived(meters.some(m => m.endsAt !== null));
  $effect(() => {
    if (!running) return;
    now = Date.now();
    const timer = setInterval(() => (now = Date.now()), 1000);
    return () => clearInterval(timer);
  });
  const first = $derived(timerWidget(meters, now));
  const rest = $derived(meters.filter(m => m.id !== first?.id).flatMap(m => timerWidget([m], now) ?? []));

  const run = (t: TimerWidget) => void todayOp({ op: t.running ? 'timerPause' : 'timerStart', id: t.id });
  const verb = (t: TimerWidget) => (t.running ? 'Duraklat' : 'Başlat');
  const time = (t: TimerWidget) => (t.finished ? 'Bitti' : t.label);
  /** Yeni sayaç kurulur kurulmaz çalışır. */
  async function fresh(minutes: number) {
    const before = new Set(meters.map(m => m.id));
    if (!(await todayOp({ op: 'meterAdd', name: `Sayaç, ${minutes} dk`, minutes, color: '', sound: true }))) return;
    const id = wd.today?.meters.find(m => !before.has(m.id))?.id;
    if (id !== undefined) await todayOp({ op: 'timerStart', id });
  }
</script>

{#snippet others()}
  {#each rest as t (t.id)}
    <div class="li"><span class="grow"><b>{t.name}</b><small class="tnum">{time(t)}</small></span><button type="button" class="rd" aria-label="{t.name}: {verb(t)}" onclick={() => run(t)}><Ic name={t.running ? 'pause' : 'play'} size={14} /></button></div>
  {/each}
{/snippet}
{#snippet news()}<div class="g3">{#each MINUTES as m (m)}<button type="button" class="pill" onclick={() => fresh(m)}>{m} dk</button>{/each}</div>{/snippet}

{#if cards}
  {#if first}
    <div class="card">
      <div class="rowx">
        <span class="grow"><small>{first.name}</small><Num text={time(first)} dot={5} /></span>
        <button type="button" class="pill" onclick={() => todayOp({ op: 'timerAdd', id: first.id, minutes: 5 })}>+5 dk</button>
        <button type="button" class="play" aria-label={verb(first)} onclick={() => run(first)}><Ic name={first.running ? 'pause' : 'play'} size={15} /></button>
      </div>
      <div class="track gap12"><i style:--f={first.left}></i></div>
    </div>
  {/if}
  {#if rest.length}<div class="card tight4">{@render others()}</div>{/if}
  {#if meters.length < MAX_METERS}<div class="card"><small>Yeni sayaç</small><div class="gap8">{@render news()}</div></div>{/if}
{:else}
  <div class="hero">
    <div class="bgx pfill" style:--f={first?.left ?? 0}></div>
    <small class="t13">{first?.name ?? 'Sayaç'}</small>
    <div class="clock0"><Num text={first ? time(first) : '00:00'} dot={9} big /></div>
    {#if first}
      <div class="rowx six">
        <button type="button" class="pill main wide" onclick={() => run(first)}><Ic name={first.running ? 'pause' : 'play'} size={14} />{verb(first)}</button>
        <button type="button" class="pill" onclick={() => todayOp({ op: 'timerAdd', id: first.id, minutes: 5 })}>+5 dk</button>
      </div>
    {/if}
  </div>
  {#if rest.length}<div class="list">{@render others()}</div>{/if}
  {#if meters.length < MAX_METERS}<div class="sub">Yeni sayaç</div><div class="end6">{@render news()}</div>{/if}
{/if}
