// Widget verisinin oturum bilgisi taşımayan kısmı: ayarlar, Bugün, müzik, su, sistem, hava, nöbet ve kullanım hakları.
// Dock'un paneli yalnız bunu içe alır; oturumlara dokunan komutların izni o pencereye verilmez (scripts/capabilities.mjs).
// Oturum özeti, not ve yazma odağı data.svelte.ts'te. Yeni yoklama yok; her akış yalnız istendiği sürece açıktır.
import { call, inTauri, on } from '../lib/ipc';
import { closedTabs, NO_CLOSED, widgetOn } from '../lib/parts';
import { type AgentSession, type MusicUpdate, type NowPlaying, type PlanAccount, type Settings, type TodayData, type TodayOp, type WidgetLook, type WidgetPlace } from '../lib/types';

import { applyTheme } from '../lib/theme';
import { dayKey, weekDays } from '../lib/water';
import type { NobetData, WeatherData } from './extra';
import { gaugePrefs, type GaugePrefs } from './gauges';
import { FIRST_WIDGETS, untilNextMinute, WIDGET_IDS, type WidgetId, type WidgetLoad } from './model';
import { railPrefs, type RailPrefs } from './rail/kinds';

export const wd = $state({
  now: Date.now(),
  agents: [] as AgentSession[],
  /** Onay ya da cevap bekleyen oturum var. */
  waiting: false,
  /** Oturumlar ve limitler okundu. */
  aiRead: false,
  limits: [] as PlanAccount[],
  today: null as TodayData | null,
  /** İlk okuma başarısız oldu (kart "yükleniyor"da takılı kalmasın). */
  todayMissed: false,
  /** İlk yanıt geldi mi (Dock paneli boş hâli bir an gösterip dolmasın). */
  baseRead: false,
  musicRead: false,
  waterRead: false,
  /** Animasyon düzeyi (Ayarlar › Görünüm): 'less' ve 'off' nabzı kapatır. */
  motion: 'full' as 'full' | 'less' | 'off',
  /** AI modülü (kapalıysa oturum verisi hiç istenmez). */
  agentsOn: true,
  /** "AI kullanmıyorum" (Ayarlar › Modüller): AI modülünün kapalı olma nedeni. */
  noAi: false,
  /** "Zody'ye sor" çubuğu açık mı (kapalıysa düğmesi çizilmez). */
  askOn: true,
  todayOn: true,
  /** Yapılacaklar ve Zodymetre widget olarak kullanılabilir mi (adadaki anahtardan bağımsız). */
  todosOn: true,
  timerOn: true,
  /** Adada kapalı sekmeler: widget onları açmaz (`toTab`). */
  closedTabs: NO_CLOSED,
  musicOn: true,
  /** Sistem modülü (kapalıysa kart ölçüm istemez, "kapalı" der). */
  systemOn: true,
  load: null as WidgetLoad | null,
  /** GitHub nöbeti (Rust `widgets_nobet`: nöbetin bildikleri, ağ isteği yok). */
  nobet: null as NobetData | null,
  nobetMissed: false,
  /** Hava durumu: modül açık mı, seçili yer, son değer. */
  weatherOn: false,
  weatherCity: '',
  weather: null as WeatherData | null,
  /** Son istekte değer gelmedi (çevrimdışı ya da ilk istek sürüyor); kart "yükleniyor"da takılı kalmasın. */
  weatherMissed: false,
  /** Su ve mola modülü: bugünün bardakları ve hedef. */
  waterOn: true,
  waterGoal: 8,
  /** Su saatleri (saat): hedef bu aralığa yayılır. */
  waterFrom: 9,
  waterTo: 21,
  glasses: 0,
  /** Bugünden önceki altı günün bardakları, eskiden yeniye. */
  waterWeek: [0, 0, 0, 0, 0, 0] as number[],
  /** Kullanıcının seçtiği widget'lar ve sırası; ayarlar gelene kadar null (hiçbiri çizilmez/okunmaz). */
  list: null as readonly WidgetId[] | null,
  /** Masaüstündeki yer ve boyutlar (layout.ts çözer). */
  places: [] as WidgetPlace[],
  /** Çekmecenin kendi listesi ve yerleşimi (drawer-layout.ts çözer); masaüstündekinden bağımsız. */
  drawerList: null as readonly WidgetId[] | null,
  drawerPlaces: [] as WidgetPlace[],
  /** Çentikteki rayın ayarları (rail/); ayarlar gelene kadar null. */
  rail: null as RailPrefs | null,
  /** "Göstergeler" kartının halkaları ve bütün gösterge kartlarında ortadaki (gauges.ts). */
  gauges: { rings: [], face: 'icon' } as GaugePrefs,
  /** Görünüm: 'island' sade (tek nötr zemin), 'black' siyah, 'color' her widget kendi renginde (colors.css `data-look`). */
  look: 'island' as WidgetLook,
  /** Saat notu (Ayarlar › Saat ile aynı metin). */
  note: '',
  /** Tatlı Zody'ler (Görünüm): AI'lar kendi karakteriyle çizilir (Face.svelte). */
  cute: false,
  music: null as NowPlaying | null,
  artUrl: null as string | null,
});

const known = (list: readonly string[] | undefined) => (list ?? FIRST_WIDGETS).filter((id): id is WidgetId => (WIDGET_IDS as readonly string[]).includes(id));
export function setLook(look: WidgetLook): void {
  wd.look = look;
  document.documentElement.dataset.look = look;
}

function prefs(s: Settings | undefined, themed: boolean) {
  if (!s) return;
  setLook(s.features?.widgetLook ?? 'island');
  if (themed && s.appearance) applyTheme(s.appearance.theme, s.appearance.surface, s.appearance.layout, s.appearance.pixelTone);
  wd.cute = !!s.appearance?.cuteZody;
  wd.motion = s.island?.motion ?? 'full';
  const on = (id: Parameters<typeof widgetOn>[1]) => (s.modules && s.features ? widgetOn(s, id) : true);
  wd.closedTabs = s.modules && s.features ? closedTabs(s) : NO_CLOSED;
  wd.agentsOn = on('agents');
  wd.noAi = s.modules?.noAi ?? false;
  wd.askOn = s.features?.askBar ?? true;
  wd.todayOn = on('agenda');
  wd.todosOn = on('todos');
  wd.timerOn = on('meters');
  wd.musicOn = on('music');
  wd.systemOn = on('system');
  wd.note = s.clock?.note ?? '';
  wd.waterOn = on('water');
  wd.waterGoal = s.features?.waterGoal ?? 8;
  wd.waterFrom = s.features?.waterFrom ?? 9;
  wd.waterTo = s.features?.waterTo ?? 21;
  wd.weatherOn = s.modules && s.features ? widgetOn(s, 'weather') : false;
  wd.weatherCity = s.features?.weatherCity ?? '';
  // Liste aynıysa dokunulmaz: akışlar boşuna yeniden kurulmasın.
  const list = known(s.features?.widgetList);
  const drawer = known(s.features?.drawerList);
  if (!wd.drawerList || wd.drawerList.join() !== drawer.join()) wd.drawerList = drawer;
  wd.drawerPlaces = s.features?.drawerPlaces ?? [];
  wd.rail = railPrefs(s);
  wd.gauges = gaugePrefs(s);
  if (!wd.list || wd.list.join() !== list.join()) wd.list = list;
  wd.places = s.features?.widgetPlaces ?? [];
  wd.baseRead = true;
}

/** Ortak: ayarlar ve dakika tiki. Her pencere bir kez çağırır. `themed` yanlışsa pencere temasını kendi uygular (Dock). */
export function watchBase(themed = true): () => void {
  const apply = (s: Settings | undefined) => prefs(s, themed);
  void call<Settings>('get_settings').then(apply);
  // Tarayıcı önizlemesi (pnpm dev): örnek veri; uygulama derlemesine girmez.
  if (import.meta.env.DEV && !inTauri) void import('./preview').then(p => p.fill(wd, themed));
  const stop = on<Settings>('settings://changed', apply);
  let timer: ReturnType<typeof setTimeout>;
  const tick = () => {
    wd.now = Date.now();
    timer = setTimeout(tick, untilNextMinute(wd.now));
  };
  tick();
  return () => {
    clearTimeout(timer);
    stop();
  };
}

/** Yalnız kullanım hakları (Dock'un Zody karosu: oturum bilgisi dock'a gitmez, durumlar `dock://zody` ile gelir). */
export function watchLimits(read = () => {}): () => void {
  void call<PlanAccount[]>('plan_accounts').then(a => {
    if (a) wd.limits = a;
    read();
  });
  return on<PlanAccount[]>('limits://changed', a => (wd.limits = a));
}

/** Saat + sıradaki widget'ı için (Bugün verisi: ajanda ve yapılacaklar). */
export function watchToday(): () => void {
  void call<TodayData>('today_snapshot').then(t => (t ? (wd.today = t) : (wd.todayMissed = true)));
  return on<TodayData>('today://changed', t => (wd.today = t));
}

/** Müzik widget'ı için. Olay aynı `music://now` (Rust `widgets::fanout`: yalnız açık widget penceresine). Kapak adresi
 *  yalnız değişince gelir; parça değişip kapak gelmediyse eskisi atılır (ada mantığıyla aynı). */
export function watchMusic(): () => void {
  const apply = (u: MusicUpdate) => {
    const previous = wd.music?.artId ?? null;
    wd.music = u.now;
    wd.musicRead = true;
    const id = u.now?.artId ?? null;
    if (u.art) wd.artUrl = u.art;
    else if (id === null || id !== previous) wd.artUrl = null;
  };
  void call<MusicUpdate>('music_snapshot').then(u => u && apply(u));
  return on<MusicUpdate>('music://now', apply);
}

/** Su widget'ı için: açılışta, gün dönünce ve bardak sayılınca (ada ya da başka pencere) tazelenir. */
export function watchWater(): () => void {
  const day = $derived(dayKey(new Date(wd.now)));
  $effect(() => {
    void call<{ day: string; glasses: number }[]>('water_days', { day }).then(days => {
      if (!days) return;
      const count = (key: string) => days.find(d => d.day === key)?.glasses ?? 0;
      wd.glasses = count(day);
      wd.waterWeek = weekDays(new Date()).slice(0, 6).map(count);
      wd.waterRead = true;
    });
  });
  return on<number>('water://changed', n => (wd.glasses = n));
}

export async function drink(delta: 1 | -1): Promise<void> {
  const n = await call<number>('water_log', { day: dayKey(new Date()), delta });
  if (n !== undefined) wd.glasses = n;
}

/** Widget'lardan Bugün komutu (iş ekle/işaretle/sil, Zodymetre). Sonuç `today://changed` ile de gelir; yapılamazsa false. */
export async function todayOp(op: TodayOp): Promise<boolean> {
  const next = await call<TodayData>('today_apply', { op });
  if (next) wd.today = next;
  return !!next;
}

/** Widget'a tıklayınca ada ilgili sekmede açılır (Rust `widgets_open` izin listesi); 'ask' Zody'ye sor çubuğudur. */
export function openTab(target: 'ai' | 'music' | 'today' | 'todos' | 'agenda' | 'meters' | 'pc' | 'zody' | 'ask'): void {
  void call('widgets_open', { target });
}

/** Adayı açan düğmenin özellikleri: sekmesi adada kapalıysa düğme basılmaz ve adadan söz etmez. */
export function toTab(target: Parameters<typeof openTab>[0]) {
  const closed = wd.closedTabs.has(target);
  return { disabled: closed, title: closed ? undefined : 'Adada aç', onclick: () => openTab(target) };
}

/** Çalan uygulamanın penceresi ya da sekmesi. */
export function openPlayer(): void {
  void call('music_focus');
}

export function musicControl(action: 'toggle' | 'next' | 'prev'): void {
  void call('music_control', { action });
}

/** Sistem widget'ı ve göstergeler için. `temps`: dereceler de (Rust yalnız masaüstüne ve çekmeceye verir). Rust yalnız bu pencere görünürken ölçer (`widgets_system`): pencere gizlenince ya da kart
 *  kalkınca ölçüm durur, tam ekranda Rust kendisi durdurur. Gizliyken gelen son değer ekranda eskimesin diye atılır. */
export function watchSystem(temps = false): () => void {
  const report = () => {
    const visible = document.visibilityState === 'visible' && wd.systemOn;
    void call('widgets_system', { on: visible, temps: visible && temps });
    if (!visible) wd.load = null;
  };
  const stop = on<WidgetLoad>('system://widget', l => (wd.load = l));
  document.addEventListener('visibilitychange', report);
  report();
  return () => {
    document.removeEventListener('visibilitychange', report);
    void call('widgets_system', { on: false });
    stop();
  };
}

/** Çentikteki bilgisayar görünümü için: ölçümler (dereceleriyle) yalnız ray açıkken istenir. */
export const watchLoad = (): (() => void) => on<WidgetLoad>('system://widget', l => (wd.load = l));
export function measure(on: boolean): void {
  if (!on && inTauri) wd.load = null;
  void call('widgets_system', { on, temps: on });
}

/** GitHub nöbeti widget'ı için: nöbetin zaten bildiği (Rust yeni istek atmaz). Nöbet bakınca `nobet://widget` ile
 *  tazelenir; ayar değişince (nöbet açıldı/kapandı) ve widget yeniden görünür olunca bir kez daha sorulur. */
export function watchNobet(): () => void {
  const ask = () => {
    if (document.visibilityState === 'visible') void call<NobetData>('widgets_nobet').then(d => (d ? (wd.nobet = d) : (wd.nobetMissed = true)));
  };
  const stops = [on<NobetData>('nobet://widget', d => (wd.nobet = d)), on<Settings>('settings://changed', ask)];
  document.addEventListener('visibilitychange', ask);
  ask();
  return () => {
    document.removeEventListener('visibilitychange', ask);
    stops.forEach(stop => stop());
  };
}

/** Hava widget'ı için. Stack bunu yalnız modül açık ve şehir seçiliyken başlatır (ayar değişince durdurur/yeniden
 *  kurar). Rust en çok 30 dakikada bir Open-Meteo'ya gider, aradaki çağrılar önbellekten döner; burada widget
 *  yalnız görünürken 31 dakikada bir sorulur. Değer gelmediyse (açılışta ağ yok, ya da isteği o an başka pencere
 *  yapıyor) 15 sn, sonra 5 dakikada bir yeniden sorulur; ağa çıkma sıklığını yine Rust sınırlar. Gizliyken
 *  zamanlayıcı da istek de yok. */
export function watchWeather(): () => void {
  let timer: ReturnType<typeof setTimeout> | undefined;
  /** Kapanan ya da yenilenen isteğin geç yanıtı yeni zamanlayıcı kurmasın. */
  let turn = 0;
  let misses = 0;
  const stopTimer = () => {
    if (timer !== undefined) clearTimeout(timer);
    timer = undefined;
  };
  const ask = () => {
    stopTimer();
    const mine = ++turn;
    if (document.visibilityState !== 'visible') return;
    void call<WeatherData | null>('widgets_weather').then(w => {
      if (mine !== turn) return;
      if (w) wd.weather = w;
      misses = w ? 0 : misses + 1;
      wd.weatherMissed = misses > 1;
      timer = setTimeout(ask, w ? 31 * 60_000 : misses === 1 ? 15_000 : 5 * 60_000 + 5_000);
    });
  };
  document.addEventListener('visibilitychange', ask);
  ask();
  return () => {
    turn++;
    stopTimer();
    document.removeEventListener('visibilitychange', ask);
  };
}

/** Kapanan Dock paneli tuttuğu veriyi bırakır (Flyout penceresi açık kalır). */
export function forget(): void {
  Object.assign(wd, { limits: [], today: null, todayMissed: false, load: null, nobet: null, nobetMissed: false, weather: null, weatherMissed: false, music: null, artUrl: null, musicRead: false, waterRead: false });
}
