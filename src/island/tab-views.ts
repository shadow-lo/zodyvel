// Sekme görünümlerinin tembel yükleyicileri (Faz 2b sekme kaydının bileşen yarısı; veri yarısı lib/tabs.ts).
// Her görünüm ayrı bir parça (chunk) olarak paketlenir ve ancak sekmesi görünür olduğunda yüklenir:
// kapalı modülün ekranı hiç indirilmez, derlenmez, RAM tutmaz. `TAB_VIEWS` `Record<Tab, …>` olduğundan
// kayda eklenen yeni bir sekme burada yükleyicisi yazılmadan derlenmez.

import type { Component } from 'svelte';
import type { Tab } from '../lib/tabs';

type Loader = () => Promise<{ default: Component<any> }>;

export const VIEWS = {
  miniAI: () => import('./views/MiniAI.svelte'),
  // Karşılamada mini menü (Özellikler, varsayılan kapalı): ısıtılmaz, açıkken ilk görünüşte yüklenir.
  miniMenu: () => import('./views/MiniMenu.svelte'),
  // Sekmeler › Karşılama Ekranı kartları (lib/home.ts): yalnız o açılış ekranı seçiliyken ısıtılır (IslandStage).
  home: () => import('./views/HomeView.svelte'),
  detailAI: () => import('./views/DetailAI.svelte'),
  github: () => import('./views/DetailGithub.svelte'),
  write: () => import('./views/WriteScene.svelte'),
  search: () => import('./views/SearchScene.svelte'),
  clock: () => import('./views/ClockHome.svelte'),
  cockpit: () => import('./views/CockpitHome.svelte'),
  cockpitPeek: () => import('./views/CockpitPeek.svelte'),
  inbox: () => import('./views/InboxView.svelte'),
  profiles: () => import('./views/ProfileStrip.svelte'),
  context: () => import('./views/ContextView.svelte'),
  music: () => import('./views/DetailMusic.svelte'),
  today: () => import('./views/DetailToday.svelte'),
  todos: () => import('./views/TodosView.svelte'),
  agenda: () => import('./views/AgendaView.svelte'),
  modes: () => import('./views/ModesView.svelte'),
  mail: () => import('./views/MailView.svelte'),
  pc: () => import('./views/SystemView.svelte'),
  shelf: () => import('./views/ShelfView.svelte'),
  zody: () => import('./views/ZodyChat.svelte'),
  meters: () => import('./views/MetersView.svelte'),
  apps: () => import('./views/AppsView.svelte'),
  // Sade temasının küçük ekranları: yalnız o temada istenir.
  sadeHome: () => import('./views/sade/SadeHome.svelte'),
  sadeAI: () => import('./views/sade/SadeAI.svelte'),
  sadeMusic: () => import('./views/sade/SadeMusic.svelte'),
  sadeMail: () => import('./views/sade/SadeMail.svelte'),
  sadeToday: () => import('./views/sade/SadeToday.svelte'),
  sadeZody: () => import('./views/sade/SadeZody.svelte'),
  sadeMore: () => import('./views/sade/SadeMore.svelte'),
  sadeMeters: () => import('./views/sade/SadeMeters.svelte'),
  sadeModes: () => import('./views/sade/SadeModes.svelte'),
  sadeShelf: () => import('./views/sade/SadeShelf.svelte'),
  sadeGithub: () => import('./views/sade/SadeGithub.svelte'),
  sadePc: () => import('./views/sade/SadePc.svelte'),
  sadeApps: () => import('./views/sade/SadeApps.svelte'),
  sadeSearch: () => import('./views/sade/SadeSearch.svelte'),
  sadeNotch: () => import('./views/sade/SadeNotch.svelte'),
} satisfies Record<string, Loader>;

export type ViewKey = keyof typeof VIEWS;

/** Sekme görünürken ısıtılacak görünümler. GitHub ayrıntısı, yazma sahnesi ve arama çubuğu istenince yüklenir. */
export const TAB_VIEWS = {
  clock: ['clock'],
  cockpit: ['cockpitPeek', 'cockpit', 'miniAI'],
  inbox: ['inbox'],
  context: ['context'],
  ai: ['miniAI', 'detailAI'],
  music: ['music'],
  today: ['today'],
  todos: ['todos'],
  agenda: ['agenda'],
  modes: ['modes'],
  mail: ['mail'],
  pc: ['pc'],
  shelf: ['shelf'],
  zody: ['zody'],
  meters: ['meters'],
  apps: ['apps'],
  // Yalnız Sade'de: COMPACT_VIEWS.
  github: [],
  more: [],
} satisfies Record<Tab, ViewKey[]>;

/** Sade temasında sekmelerin ekranı (listede olmayan bölüm: ızgara). Arama ve kapalı ada istenince yüklenir. */
export const COMPACT_VIEWS: Partial<Record<Tab, ViewKey>> = {
  ai: 'sadeAI',
  music: 'sadeMusic',
  mail: 'sadeMail',
  today: 'sadeToday',
  zody: 'sadeZody',
  more: 'sadeMore',
  meters: 'sadeMeters',
  modes: 'sadeModes',
  shelf: 'sadeShelf',
  github: 'sadeGithub',
  pc: 'sadePc',
  apps: 'sadeApps',
};
