// Başlat menüsünün verisi. Yalnız menü açıkken ve yalnız açık modüller için okunur (model.ts `feedsOf`); kapanınca
// dinleyiciler ve zamanlayıcı kalkar, uygulama listesi ve simgeleri bırakılır (sabitlerin simgesi kalır, sonraki açılış
// anında çizilsin). Ada mağazası (lib/store) bilerek kullanılmaz: bu pencereye adanın bütün izinlerini açardı.
import { NO_CLOSED } from '../lib/parts';
import type { AskSnap } from '../lib/ask';
import type { WinSetting } from '../lib/quick';
import { call, callOrThrow, inTauri, on } from '../lib/ipc';
import type { AgentSession, MusicUpdate, NowPlaying, PlanAccount, StartWidgets, TodayData } from '../lib/types';
import { usageSpans } from '../lib/usage';
import type { WeatherData } from '../widgets/extra';
import { untilNextMinute, type WidgetLoad } from '../widgets/model';
import type { Changes, Work } from './cards';
import type { Feeds, FolderId, PowerId, RecentFile, StartApp } from './model';

/** Ayarlar penceresinin son sayfa anahtarı (settings/state.svelte.ts); yeni pencere bu sayfayla açılır. */
const PAGE_KEY = 'zodyvel.settings.page';
/** Adadaki sohbet bu sürede hiç yanıt vermezse söylenir. */
const ASK_WAIT_MS = 4000;

export const sd = $state({
  now: Date.now(),
  agents: [] as AgentSession[],
  music: null as NowPlaying | null,
  artUrl: null as string | null,
  today: null as TodayData | null,
  weather: null as WeatherData | null,
  /** Hesapların kalan hakkı; null: daha okunmadı. */
  limits: null as PlanAccount[] | null,
  /** Bugünkü iş; null: daha okunmadı, false: okunamadı. */
  work: null as Work | null | false,
  /** Yerel depolar; null: daha bakılmadı, false: bakılamadı. */
  changes: null as Changes | null | false,
  /** Son ölçüm; yalnız Bilgisayar karosu alandayken ve menü açıkken. */
  load: null as WidgetLoad | null,
  /** Adada kapalı sekmeler (ayarlardan): karoları adayı açmaz (`toIsland`). */
  closedTabs: NO_CLOSED,
  /** Not karosunun metni (ayarlardan). */
  memo: '',
  /** Bütün uygulamalar; null: daha okunmadı. */
  apps: null as StartApp[] | null,
  /** Son açılan dosyalar; null: daha okunmadı. Yalnız menü açıkken durur. */
  files: null as RecentFile[] | null,
  icons: {} as Record<string, string>,
  /** Bu açılıştaki Zody sohbeti; null: daha bir şey sorulmadı. */
  chat: null as AskSnap | null,
  /** Son başarısız işin cümlesi. */
  note: '',
});

/** Windows ayarları; null: daha okunmadı (arama yazılınca istenir). Uzun ve değişmeyen liste, derin izlenmez. */
let windows = $state.raw<WinSetting[] | null>(null);
export const windowsList = (): readonly WinSetting[] => windows ?? [];

const asked = new Set<string>();
let loading: Promise<void> | null = null;
let reading: Promise<void> | null = null;
let settingsLoad: Promise<void> | null = null;
let turn = 0;
/** Dosya listesinin turu: menü açılınca da kapanınca da artar. */
let fileTurn = 0;
let askTimer: ReturnType<typeof setTimeout> | undefined;

function applyMusic(u: MusicUpdate | undefined) {
  if (!u) return;
  const previous = sd.music?.artId ?? null;
  sd.music = u.now;
  const id = u.now?.artId ?? null;
  if (u.art) sd.artUrl = u.art;
  else if (id === null || id !== previous) sd.artUrl = null;
}

/** Açık modüllerin akışı; dönen fonksiyon hepsini bırakır. */
export function watch(feeds: Feeds): () => void {
  let timer: ReturnType<typeof setTimeout>;
  const tick = () => {
    sd.now = Date.now();
    timer = setTimeout(tick, untilNextMinute(sd.now));
  };
  tick();
  const stops = [() => clearTimeout(timer)];
  if (!inTauri) return () => stops.forEach(stop => stop());
  let live = true;
  stops.push(() => (live = false));
  if (feeds.ai) {
    void call<{ agents: AgentSession[] } | null>('widgets_agents').then(s => live && s && (sd.agents = s.agents));
    stops.push(on<{ agents: AgentSession[] }>('agents://summary', s => (sd.agents = s.agents)));
  } else sd.agents = [];
  if (feeds.music) {
    void call<MusicUpdate>('music_snapshot').then(u => live && applyMusic(u));
    stops.push(on<MusicUpdate>('music://now', applyMusic));
  } else [sd.music, sd.artUrl] = [null, null];
  if (feeds.plans || feeds.todos || feeds.timer) {
    void call<TodayData>('today_snapshot').then(t => live && t && (sd.today = t));
    stops.push(on<TodayData>('today://changed', t => (sd.today = t)));
  } else sd.today = null;
  if (feeds.weather) void call<WeatherData | null>('widgets_weather').then(w => live && (sd.weather = w ?? null));
  else sd.weather = null;
  if (feeds.limits) {
    void call<PlanAccount[]>('plan_accounts').then(a => live && (sd.limits = a ?? []));
    stops.push(on<PlanAccount[]>('limits://changed', a => (sd.limits = a)));
  } else sd.limits = null;
  return () => stops.forEach(stop => stop());
}

/** Bugünkü işi bir kez okur; eski sayı yenisi gelene kadar durur. Dönen fonksiyon cevabı yok sayar (menü kapandı, karo
 *  kaldırıldı); okumayı Rust kendisi keser. */
export function readWork(): () => void {
  if (!inTauri) return () => {};
  let live = true;
  // Aralıklar AI paneliyle aynı 14 gün: daha kısası panelin okunmuş satırlarını attırırdı (Rust usage::work_today).
  const { today, days } = usageSpans(new Date());
  void call<Work | null>('start_usage', { today, days }).then(w => live && (sd.work = w ?? (sd.work || false)));
  return () => void (live = false);
}

/** Yerel depolara bir kez bakar (`readWork` gibi). */
export function readChanges(): () => void {
  if (!inTauri) return () => {};
  let live = true;
  void call<Changes | null>('start_changes').then(c => live && (sd.changes = c ?? (sd.changes || false)));
  return () => void (live = false);
}

/** Bilgisayar karosu: ölçümü başlatır, dönen fonksiyon durdurur. */
export function watchLoad(): () => void {
  if (!inTauri) return () => {};
  const off = on<WidgetLoad>('system://widget', l => (sd.load = l));
  void call('widgets_system', { on: true });
  return () => {
    off();
    void call('widgets_system', { on: false });
    sd.load = null;
  };
}

/** Uygulama listesini bu açılışta bir kez ister; dönen söz liste gelince biter. */
export async function needApps(): Promise<void> {
  if (sd.apps || !inTauri) return;
  if (loading) return loading;
  const mine = turn;
  loading = call<StartApp[]>('start_apps').then(list => {
    if (mine === turn) [sd.apps, loading] = [list ?? [], null];
  });
  return loading;
}

/** Windows ayarlarını bu açılışta bir kez ister. */
export async function needWindows(): Promise<void> {
  if (windows || !inTauri) return;
  if (settingsLoad) return settingsLoad;
  const mine = turn;
  settingsLoad = call<WinSetting[]>('start_settings').then(list => {
    if (mine === turn) [windows, settingsLoad] = [list ?? [], null];
  });
  return settingsLoad;
}

/** Son açılan dosyaları bu açılışta bir kez ister. */
export async function needFiles(): Promise<void> {
  if (sd.files || !inTauri) return;
  if (reading) return reading;
  const mine = fileTurn;
  reading = call<RecentFile[]>('start_files').then(list => {
    if (mine === fileTurn) [sd.files, reading] = [list ?? [], null];
  });
  return reading;
}

/** Dosya listesini unutur. Rust pencere gizlenince kendi listesini siler, eski kimlikler artık hiçbir dosyayı açmaz;
 *  bu yüzden her açılışta da çağrılır (kapanış yarıda kalmış olabilir). */
export function dropFiles(): void {
  // Tarayıcı önizlemesinde liste örnek veridir, yeniden istenemez.
  if (!inTauri) return;
  fileTurn++;
  reading = null;
  sd.files = null;
}

/** Simgeyi bir kez ister (yalnız görünen öğeler için çağrılır). */
export function needIcon(id: string): void {
  if (asked.has(id) || !inTauri) return;
  asked.add(id);
  const mine = turn;
  void call<string | null>('start_icon', { id }).then(url => {
    if (mine !== turn) asked.delete(id);
    else if (url) sd.icons[id] = url;
  });
}

/** Menü kapandı: liste, sohbet ve sabit olmayanların simgeleri bırakılır. */
export function release(pins: readonly string[]): void {
  turn++;
  loading = null;
  settingsLoad = null;
  windows = null;
  dropFiles();
  clearTimeout(askTimer);
  sd.apps = null;
  sd.chat = null;
  sd.note = '';
  sd.icons = Object.fromEntries(Object.entries(sd.icons).filter(([id]) => pins.includes(id)));
  asked.clear();
  Object.keys(sd.icons).forEach(id => asked.add(id));
}

/** Komutu çalıştırır; olmazsa nedenini gösterir. */
async function run(name: string, args: Record<string, unknown>, fallback: string): Promise<boolean> {
  sd.note = '';
  // Tarayıcı önizlemesi.
  if (!inTauri) return true;
  try {
    await callOrThrow(name, args);
    return true;
  } catch (error) {
    sd.note = typeof error === 'string' ? error : fallback;
    return false;
  }
}

export const openApp = (id: string, admin = false) => run('start_open', { id, admin }, 'Uygulama açılamadı.');
export const openWindows = (id: string) => run('start_setting_open', { id }, 'Ayar açılamadı.');
/** Windows Ayarları'nın ana sayfası (Rust winsettings.rs `HOME`). */
export const WINDOWS_HOME = 'home';
export const revealApp = (id: string) => run('start_reveal', { id }, 'Dosya konumu bulunamadı.');
export const searchWeb = (query: string) => run('start_web', { query }, 'Tarayıcı açılamadı.');
export const openUrl = (url: string) => run('start_url', { url }, 'Adres açılamadı.');
export const savePins = (ids: readonly string[]) => run('start_pins_set', { ids }, 'Sabitler kaydedilemedi.');
export const openFile = (id: string, reveal = false) => run('start_file', { id, reveal }, 'Dosya açılamadı.');
export const openFolder = (which: FolderId, reveal = false) => run('start_folder', { which, reveal }, 'Klasör açılamadı.');
export const openProject = (project: string) => run('start_project_open', { project }, 'Uygulamalar açılamadı.');
export const openProjectFolder = (project: string) => run('start_project_folder', { project }, 'Klasör açılamadı.');
export const saveProject = (project: string, ids: readonly string[]) => run('start_project_set', { project, ids }, 'Seçim kaydedilemedi.');
export const saveWidgets = (widgets: StartWidgets) => run('start_widgets_set', { widgets }, 'Düzen kaydedilemedi.');
export const power = (choice: PowerId) => run('start_power', { choice }, 'İşlem başlatılamadı.');
/** İşi işaretler ya da işaretini kaldırır; yeni liste `today://changed` ile gelir. */
export function markTodo(id: number): void {
  if (inTauri) return void run('start_todo', { id }, 'İş işaretlenemedi.');
  const todo = sd.today?.todos.find(t => t.id === id);
  if (todo) todo.done = !todo.done;
}
/** Sayacı başlatır ya da duraklatır; `id` yoksa 25 dakikalık bir tane kurulur. Yeni hâli `today://changed` ile gelir. */
export const runTimer = (id: number | null, go: boolean) => run('start_timer', { id, run: go }, 'Sayaç değiştirilemedi.');
/** Notu kaydeder. Yazılan metin kaydedilemese de karoda kalır. */
export function saveNote(text: string): Promise<boolean> {
  sd.memo = text.trim();
  return run('start_note', { text }, 'Not kaydedilemedi.');
}
/** "Adada gör": menü kapanır, ada ilgili sekmede açılır. */
export const onIsland = (target: 'ai' | 'agenda' | 'todos' | 'music' | 'zody' | 'meters' | 'pc' | 'github') => run('start_island', { target }, 'Ada açılamadı.');

/** Adayı açan düğmenin özellikleri; sekmesi adada kapalıysa düğme basılmaz. */
export function toIsland(target: Parameters<typeof onIsland>[0]) {
  const closed = sd.closedTabs.has(target);
  return { disabled: closed, title: closed ? undefined : 'Adada aç', onclick: () => void onIsland(target) };
}

export function openSettings(page?: string): void {
  if (page) {
    try {
      localStorage.setItem(PAGE_KEY, page);
    } catch {
      // Depolama kapalıysa pencere son sayfasıyla açılır.
    }
  }
  void call('start_close', { restore: false });
  void call('open_settings', { page: page ?? null });
}

export function musicControl(action: 'toggle' | 'next' | 'prev'): void {
  void call('music_control', { action });
}

/** Zody'ye sorar. Metin adadaki sohbet yoluna gider, cevap `watchAsk` ile gelir; hiçbir yere yazılmaz. */
export async function ask(text: string): Promise<void> {
  if (sd.chat?.busy) return;
  const before = sd.chat;
  sd.chat = { busy: true, items: before?.items ?? [] };
  if (!(await run('start_ask', { text, fresh: before === null }, 'Zody’ye iletilemedi.'))) return void (sd.chat = before);
  clearTimeout(askTimer);
  askTimer = setTimeout(() => {
    sd.chat = before;
    sd.note = 'Zody’den cevap gelmedi.';
  }, ASK_WAIT_MS);
}

export function watchAsk(): () => void {
  return on<AskSnap>('ask://reply', snap => {
    // Menü kapandıktan sonra gelen cevap çizilmez.
    if (!sd.chat) return;
    clearTimeout(askTimer);
    sd.chat = snap;
  });
}
