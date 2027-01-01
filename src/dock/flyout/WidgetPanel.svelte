<script lang="ts">
  // Dock karosunun kendi paneli (eskiz ve plan: design/dock-widget-panel). İçerik karoya göre, görünüm Ayarlar › Dock ›
  // Widget panelleri: dolgulu ya da kartlı. Yalnız bu karonun verisi ve yalnız panel açıkken dinlenir; kapanınca
  // dinleyiciler ve veri bırakılır. Yerleşim ve renkler widget-panel.css.
  import { onMount, untrack } from 'svelte';
  import { call, inTauri, on, send } from '../../lib/ipc';
  import { forget, openTab, watchBase, watchLimits, watchMusic, watchNobet, watchSystem, watchToday, watchWater, watchWeather, wd } from '../../widgets/data-core.svelte';
  import { TABS } from '../panel-kind';
  import type { AiRow } from '../panel-view';
  import type { TileId } from '../tiles';
  import Agenda from './panels/Agenda.svelte';
  import Ai from './panels/Ai.svelte';
  import Github from './panels/Github.svelte';
  import Ic from './panels/Ic.svelte';
  import Music from './panels/Music.svelte';
  import System from './panels/System.svelte';
  import Timer from './panels/Timer.svelte';
  import Todos from './panels/Todos.svelte';
  import Water from './panels/Water.svelte';
  import Weather from './panels/Weather.svelte';
  import './widget-panel.css';

  type Props = {
    id: TileId;
    cards: boolean;
    /** İlk veri geldi: panel dolu görünebilir (Flyout.svelte en çok kısa bir süre bekler). */
    onready: () => void;
    close: () => void;
  };
  let { id, cards, onready, close }: Props = $props();
  let rows = $state.raw<AiRow[] | null>(null);

  function watchAi() {
    void call<AiRow[]>('dock_ai_rows').then(r => r && (rows = r));
    if (import.meta.env.DEV && !inTauri) void import('../demo').then(m => (rows = m.demoAiRows()));
    const stops = [on<AiRow[]>('dock://ai', r => (rows = r)), watchLimits()];
    return () => stops.forEach(stop => stop());
  }
  const WATCH: Record<TileId, () => () => void> = { ai: watchAi, music: watchMusic, weather: watchWeather, water: watchWater, system: () => watchSystem(), todos: watchToday, timer: watchToday, github: watchNobet, calendar: watchToday };
  onMount(() => {
    const stop = watchBase(false);
    return () => {
      stop();
      forget();
    };
  });
  $effect(() => {
    const watch = WATCH[id];
    return untrack(watch);
  });

  const known = $derived.by(() => {
    switch (id) {
      case 'ai': return rows !== null;
      case 'music': return wd.musicRead;
      case 'weather': return wd.weather !== null;
      case 'water': return wd.waterRead && wd.baseRead;
      case 'system': return wd.load !== null;
      case 'github': return wd.nobet !== null;
      default: return wd.today !== null;
    }
  });
  $effect(() => {
    if (known) onready();
  });

  const foot = $derived(id === 'system' ? 'Görev Yöneticisi' : id === 'calendar' ? 'Takvimi aç' : id === 'music' ? 'Şarkı sözleri adada' : 'Adada aç');
  /** Adada kapalı parçanın sekmesi yok: düğmesi de yok. */
  const leaves = $derived(id === 'system' || id === 'calendar' || !wd.closedTabs.has(TABS[id]));
  function leave() {
    // Dock takvimi aynı pencerede, aynı yerde açılır.
    if (id === 'calendar') return void call('dock_flyout', { kind: 'calendar', left: 0, width: 0 });
    if (id === 'system') void call('open_task_manager');
    else openTab(TABS[id]);
    close();
  }
</script>

{#if id === 'ai'}<Ai {cards} rows={rows ?? []} {close} />
{:else if id === 'music'}<Music {cards} {close} />
{:else if id === 'weather'}<Weather {cards} />
{:else if id === 'water'}<Water {cards} />
{:else if id === 'system'}<System {cards} />
{:else if id === 'todos'}<Todos {cards} />
{:else if id === 'timer'}<Timer {cards} />
{:else if id === 'github'}<Github {cards} />
{:else}<Agenda {cards} />{/if}
<div class="foot">
  {#if leaves}<button type="button" class="lnk" onclick={leave}>{foot}<Ic name="ne" size={13} /></button>{/if}
  <!-- Ayar paneli, karonun bulunduğu dock'ta bu widget seçili açılır (Dock.svelte). -->
  <button type="button" class="ib" title="Widget'ı ayarla" aria-label="Widget'ı ayarla" onclick={() => send('dock://adjust', id)}><Ic name="set" /></button>
</div>
