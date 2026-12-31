<script lang="ts">
  // Tek widget kartı: kimliğe göre içerik. Nerede ve ne boyda duracağını bilmez; bu yüzden masaüstü ve
  // çekmece aynı kartı kullanır. Kart kutusunu doldurur ve boyuna göre dizilir (kutu `container: w / size` olmalı).
  import AiCard from './cards/AiCard.svelte';
  import CalendarCard from './cards/CalendarCard.svelte';
  import ClockCard from './cards/ClockCard.svelte';
  import GaugeCard from './cards/GaugeCard.svelte';
  import GaugesCard from './cards/GaugesCard.svelte';
  import GithubCard from './cards/GithubCard.svelte';
  import LimitCard from './cards/LimitCard.svelte';
  import MusicCard from './cards/MusicCard.svelte';
  import NoteCard from './cards/NoteCard.svelte';
  import SystemCard from './cards/SystemCard.svelte';
  import TimerCard from './cards/TimerCard.svelte';
  import TodosCard from './cards/TodosCard.svelte';
  import WaterCard from './cards/WaterCard.svelte';
  import WeatherCard from './cards/WeatherCard.svelte';
  import type { WidgetId } from './model';

  /** `editing`: düzenleme açık; seçimi kartın üstünde yapılan kart onu gösterir. */
  let { id, editing = false }: { id: WidgetId; editing?: boolean } = $props();
</script>

{#if id === 'ai'}<AiCard />
{:else if id === 'limit'}<LimitCard />
{:else if id === 'clock'}<ClockCard />
{:else if id === 'todos'}<TodosCard />
{:else if id === 'music'}<MusicCard />
{:else if id === 'timer'}<TimerCard />
{:else if id === 'note'}<NoteCard />
{:else if id === 'system'}<SystemCard />
{:else if id === 'github'}<GithubCard />
{:else if id === 'weather'}<WeatherCard />
{:else if id === 'calendar'}<CalendarCard />
{:else if id === 'water'}<WaterCard />
{:else if id === 'gauges'}<GaugesCard {editing} />
{:else}<GaugeCard {id} />{/if}
