// Başlat menüsünün saf hesapları: hangi modülün verisi okunur, uygulama sırası, sabitler, dosyalar, projeler, arama
// satırları, güç menüsü, Zody ve takvim şeridi. Pencere, olay ve komut yok (data.svelte.ts); testli (tests/start.test.ts).
import { nextPlan, untilText } from '../lib/agenda';
import { calculate, formatResult } from '../lib/calc';
import { asUrl, score, windowsHits, type WinSetting } from '../lib/quick';
import { widgetOn, type Part } from '../lib/parts';
import { type AgentSession, type NowPlaying, type Settings, type TodayData, type ZodyMood } from '../lib/types';
import { aiWidget, type SessionRow } from '../widgets/model';

/** Sabitlenen uygulama (Rust start::Pin). */
export interface Pin {
  id: string;
  name: string;
}

/** Dizindeki uygulama (Rust start/apps.rs `App`). */
export interface StartApp extends Pin {
  /** Aynı adlı uygulamaları ayıran bilgi (ör. sürüm klasörü). */
  note: string;
  admin: boolean;
  /** Dosyası bu bilgisayarda: "Dosya konumunu aç" sunulur. */
  place: boolean;
}

/** Sağ tık menüsünün satırı. */
export interface MenuItem {
  name: string;
  run: () => void;
}

/** Görünümün gösterdiği en çok sabit; Rust en çok 14 saklar (apps.rs MAX_PINS). */
export const PINS_SHOWN = { island: 12, band: 14 } as const;
export const MAX_PINS = 14;
/** Projeyle birlikte açılan en çok uygulama (Rust start/projects.rs MAX_PROJECT_APPS). */
export const PROJECT_APPS = 5;

// ───────────────────────────── modüller ─────────────────────────────

/** AI parçaları (Projeler sekmesi, Zody, Zody'ye sor) görünür mü. */
export function aiOn(s: Pick<Settings, 'modules'> | undefined): boolean {
  return !!s && !s.modules.noAi;
}

export interface Feeds {
  ai: boolean;
  plans: boolean;
  todos: boolean;
  music: boolean;
  weather: boolean;
  /** Kalan hak (Özellikler › Plan limiti). */
  limits: boolean;
  /** Bugünkü iş (Özellikler › Kullanım özeti). */
  usage: boolean;
  /** Değişiklikler (Kaynaklar › GitHub › Yerel Git). */
  git: boolean;
  timer: boolean;
  system: boolean;
}

export const NO_FEEDS: Feeds = { ai: false, plans: false, todos: false, music: false, weather: false, limits: false, usage: false, git: false, timer: false, system: false };

/** Çubuk ve halkanın rengi. */
export const TONE = { ok: 'var(--text)', warn: 'var(--amber)', bad: 'var(--st-error)' } as const;

/** Menü açıkken okunacak veriler. Kapalı modülün verisi hiç istenmez, parçası çizilmez. */
export function feedsOf(s: Pick<Settings, 'modules' | 'features'> | undefined): Feeds {
  if (!s) return NO_FEEDS;
  const f = s.features;
  const on = (id: Part) => widgetOn(s, id);
  return {
    ai: on('agents'),
    plans: on('agenda'),
    todos: on('todos'),
    music: on('music'),
    weather: on('weather') && !!f.weatherCity,
    limits: aiOn(s) && f.planLimit,
    usage: on('agents') && on('usage'),
    git: on('github') && f.localGit,
    timer: on('meters'),
    system: on('system'),
  };
}

// ───────────────────────────── uygulamalar ─────────────────────────────

const collator = new Intl.Collator('tr', { numeric: true, sensitivity: 'base' });

/** Türkçe alfabe sırası (ç c'den, ı i'den önce/sonra kendi yerinde), sayılar değerine göre. */
export function sortApps<T extends { name: string; note: string }>(apps: readonly T[]): T[] {
  return [...apps].sort((a, b) => collator.compare(a.name, b.name) || collator.compare(a.note, b.note));
}

/** Listedeki başlık harfi: Türkçe büyük harf; harf değilse "#". */
export function letterOf(name: string): string {
  const first = [...name.trim()][0] ?? '';
  return /\p{L}/u.test(first) ? first.toLocaleUpperCase('tr') : '#';
}

/** Sıralı liste; harf yalnız grubunun ilkinde yazılır. */
export function withLetters<T extends { name: string; note: string }>(apps: readonly T[]): { app: T; letter: string }[] {
  let last = '';
  return sortApps(apps).map(app => {
    const letter = letterOf(app.name);
    const first = letter !== last;
    last = letter;
    return { app, letter: first ? letter : '' };
  });
}

// ───────────────────────────── sabitler ─────────────────────────────

/** `id`yi `to` sırasına taşır; bilinmeyen kimlikte liste aynı kalır. */
export function moveId(ids: readonly string[], id: string, to: number): string[] {
  const from = ids.indexOf(id);
  if (from < 0) return [...ids];
  const out = ids.filter(x => x !== id);
  out.splice(Math.max(0, Math.min(out.length, to)), 0, id);
  return out;
}

/** Sabitler ya da kaldırır; yer yoksa null. */
export function togglePin(ids: readonly string[], id: string, max = MAX_PINS): string[] | null {
  if (ids.includes(id)) return ids.filter(x => x !== id);
  return ids.length >= max ? null : [...ids, id];
}

export interface Box {
  x: number;
  y: number;
}

/** İmlece en yakın yerin sırası (sürükleme). */
export function nearest(spots: readonly Box[], at: Box): number {
  let best = 0;
  spots.forEach((s, i) => {
    if (Math.hypot(s.x - at.x, s.y - at.y) < Math.hypot(spots[best]!.x - at.x, spots[best]!.y - at.y)) best = i;
  });
  return best;
}

export type Arrow = 'ArrowUp' | 'ArrowDown' | 'ArrowLeft' | 'ArrowRight';

/** Ok tuşuyla gidilecek öğe: o yöndekilerin en yakını, yana kayma üç kat uzak sayılır. Yoksa -1. */
export function neighbour(spots: readonly Box[], from: number, key: Arrow): number {
  const here = spots[from];
  if (!here) return spots.length ? 0 : -1;
  const flat = key === 'ArrowLeft' || key === 'ArrowRight';
  const sign = key === 'ArrowRight' || key === 'ArrowDown' ? 1 : -1;
  let best = -1;
  let cost = Infinity;
  spots.forEach((s, i) => {
    const [along, across] = flat ? [s.x - here.x, s.y - here.y] : [s.y - here.y, s.x - here.x];
    if (i === from || along * sign < 4) return;
    const c = Math.abs(along) + 3 * Math.abs(across);
    if (c < cost) [best, cost] = [i, c];
  });
  return best;
}

// ───────────────────────────── dosyalar ─────────────────────────────

/** Son açılan dosya (Rust start/files.rs). Yolu arayüze gelmez. */
export interface RecentFile {
  id: string;
  name: string;
  /** Bulunduğu klasörün adı. */
  place: string;
  /** Son açılışı (Unix ms). */
  at: number;
}

export const FOLDERS = [
  { id: 'downloads', name: 'İndirilenler', icon: 'down' },
  { id: 'documents', name: 'Belgeler', icon: 'doc' },
  { id: 'pictures', name: 'Resimler', icon: 'image' },
  { id: 'desktop', name: 'Masaüstü', icon: 'files' },
] as const;
export type FolderId = (typeof FOLDERS)[number]['id'];

/** Simge yalnız uzantıya bakar; dosyanın içi okunmaz. */
export function fileIcon(name: string): 'image' | 'doc' {
  return /\.(png|jpe?g|gif|webp|bmp|svg|ico|heic|avif|tiff?|psd|mp4|mkv|mov|avi|webm|wmv|m4v)$/i.test(name) ? 'image' : 'doc';
}

/** "şimdi", "10 dk önce", "1 sa önce", "dün", "pazartesi", "3 Ara". */
export function whenText(at: number, now: number): string {
  const minutes = Math.floor((now - at) / 60_000);
  if (minutes < 1) return 'şimdi';
  if (minutes < 60) return `${minutes} dk önce`;
  const day = (ms: number) => new Date(ms).setHours(0, 0, 0, 0);
  // Yaz saati geçişinde gün 23 ya da 25 saat sürer.
  const days = Math.round((day(now) - day(at)) / 86_400_000);
  if (days < 1) return `${Math.floor(minutes / 60)} sa önce`;
  if (days === 1) return 'dün';
  const date = new Date(at);
  if (days < 7) return date.toLocaleDateString('tr-TR', { weekday: 'long' }).toLocaleLowerCase('tr');
  return date.toLocaleDateString('tr-TR', { day: 'numeric', month: 'short', ...(date.getFullYear() === new Date(now).getFullYear() ? {} : { year: 'numeric' }) });
}

export const fileHint = (f: RecentFile, now: number) => [f.place, whenText(f.at, now)].filter(Boolean).join(', ');

// ───────────────────────────── projeler ─────────────────────────────

/** Projeyle birlikte açılacak uygulamalar (Rust start::ProjectApps). */
export interface ProjectApps {
  project: string;
  apps: Pin[];
}

export interface Project {
  name: string;
  mood: ZodyMood;
  tone: SessionRow['tone'];
  text: string;
  detail: string;
  apps: Pin[];
  /** Açık oturumu var. */
  live: boolean;
  /** Bekliyor ya da hata verdi: önce adaya bakılır. */
  look: boolean;
}

/** Oturumun projesi: klasör ya da proje adı, yoksa sohbetin adı (Rust start/projects.rs project_of ile aynı). */
export const projectOf = (a: Pick<AgentSession, 'category' | 'project'>) => a.category || a.project;

/** Projeler: oturumu olanlar (önce bekleyen, sonra çalışan), sonra uygulaması seçilmiş ama oturumu olmayanlar. */
export function projectList(agents: readonly AgentSession[], sets: readonly ProjectApps[], now: number): Project[] {
  const names = new Map(agents.map(a => [a.id, projectOf(a)]));
  const groups = new Map<string, SessionRow[]>();
  for (const row of aiWidget(agents, [], now, 50).rows) {
    const name = names.get(row.id) ?? row.project;
    groups.set(name, [...(groups.get(name) ?? []), row]);
  }
  const appsOf = (name: string) => sets.find(s => s.project === name)?.apps ?? [];
  const live = [...groups].map(([name, rows]): Project => {
    const lead = rows[0]!;
    const detail = [lead.project !== name && lead.project, lead.tone === 'work' && lead.say, rows.length > 1 && `${rows.length - 1} oturum daha`].filter(Boolean).join(', ');
    return { name, mood: lead.mood, tone: lead.tone, text: lead.text, detail, apps: appsOf(name), live: true, look: lead.tone === 'wait' || lead.tone === 'error' };
  });
  const rest = sets.filter(s => !groups.has(s.project)).map((s): Project => ({ name: s.project, mood: 'sleep', tone: 'idle', text: 'Açık oturum yok', detail: '', apps: s.apps, live: false, look: false }));
  return [...live, ...rest];
}

/** Seçim listesi: açılışta seçili olanlar başta, gerisi alfabe sırasıyla; yazılınca eşleşme sırasıyla. */
export function pickRows(apps: readonly StartApp[], first: readonly string[], query: string): StartApp[] {
  const sorted = sortApps(apps);
  if (query.trim()) {
    return sorted
      .map(app => ({ app, v: score(app.name, query) }))
      .filter(x => x.v > 0)
      .sort((a, b) => b.v - a.v)
      .map(x => x.app);
  }
  return [...sorted.filter(a => first.includes(a.id)), ...sorted.filter(a => !first.includes(a.id))];
}

// ───────────────────────────── güç ─────────────────────────────

/** `ask`: açık işi ya da Dock'u kapatır, ikinci tıklama ister. */
export const POWER = [
  { id: 'dock', name: 'Dock’u kapat', ask: true },
  { id: 'lock', name: 'Kilitle', ask: false },
  { id: 'sleep', name: 'Uyku', ask: false },
  { id: 'hibernate', name: 'Hazırda beklet', ask: false },
  { id: 'signout', name: 'Oturumu kapat', ask: true },
  { id: 'restart', name: 'Yeniden başlat', ask: true },
  { id: 'shutdown', name: 'Kapat', ask: true },
] as const;
export type PowerId = (typeof POWER)[number]['id'];
/** Menüde görünenler: Dock kapalıyken "Dock’u kapat", Windows'un güç menüsünde yokken "Hazırda beklet" yok. */
export const powerItems = (dockOn: boolean, hibernate: boolean) => POWER.filter(p => (p.id !== 'dock' || dockOn) && (p.id !== 'hibernate' || hibernate));
export type Armed = { id: PowerId; at: number } | null;

/** Çift tıklama ikinci onay sayılmasın diye iki basış arasında geçmesi gereken süre (ms). */
export const CONFIRM_AFTER = 450;

/** Bir basış: hemen mi çalışır, yoksa onay mı bekler. */
export function pressPower(armed: Armed, id: PowerId, now: number): { run: boolean; armed: Armed } {
  if (!POWER.find(p => p.id === id)?.ask) return { run: true, armed: null };
  if (armed?.id !== id) return { run: false, armed: { id, at: now } };
  return now - armed.at < CONFIRM_AFTER ? { run: false, armed } : { run: true, armed: null };
}

// ───────────────────────────── arama ─────────────────────────────

/** Ayarlar'ın sayfaları (settings/pages.ts PAGES ile aynı, test denetler): o dosya Ayarlar penceresinin durumunu da
 *  getirir, bu pencereye gereksiz izin açardı. */
export const SETTING_PAGES: readonly { id: string; name: string }[] = [
  { id: 'ekran', name: 'Ekranım' },
  { id: 'ada', name: 'Ada' },
  { id: 'sekmeler', name: 'Sekmeler ve sırası' },
  { id: 'centik', name: 'Yan çentik' },
  { id: 'widget', name: "Widget'lar" },
  { id: 'dock', name: 'Dock' },
  { id: 'baslat', name: 'Başlat menüsü' },
  { id: 'cember', name: 'Çember menü' },
  { id: 'profil', name: 'Profiller' },
  { id: 'gorunum', name: 'Görünüm' },
  { id: 'ai', name: 'Yapay zekâ' },
  { id: 'limit', name: 'Limit ve kullanım' },
  { id: 'zody', name: 'Zody asistanı' },
  { id: 'isler', name: "Zody'nin işleri" },
  { id: 'mesaj', name: 'Mesaj ve mail' },
  { id: 'mail', name: 'Mail' },
  { id: 'github', name: 'GitHub' },
  { id: 'gunluk', name: 'Günlük' },
  { id: 'pc', name: 'Bilgisayar' },
  { id: 'bildirim', name: 'Bildirim ve ses' },
  { id: 'kisayol', name: 'Kısayollar' },
  { id: 'sistem', name: 'Zodyvel' },
];
const AI_PAGES = ['limit', 'zody', 'isler'];

export type RowKind = 'calc' | 'url' | 'app' | 'project' | 'file' | 'setting' | 'winset' | 'web' | 'zody';

export interface Row {
  key: string;
  kind: RowKind;
  /** Uygulama, dosya, proje ya da sayfa kimliği; adres; yazılan metin. */
  id: string;
  title: string;
  /** Satırın sağındaki tür. */
  hint: string;
  app?: StartApp;
  file?: RecentFile;
  project?: Project;
}

export interface SearchIn {
  max: number;
  ai: boolean;
  files?: readonly RecentFile[];
  /** AI kapalıysa boş gelir. */
  projects?: readonly Project[];
  windows?: readonly WinSetting[];
  now?: number;
}

/** Arama satırları: sonuç ya da adres, eşleşmeler, tarayıcı, en sonda Zody. En çok `max` satır. */
export function searchRows(query: string, apps: readonly StartApp[], o: SearchIn): Row[] {
  const q = query.trim();
  if (!q) return [];
  const tail: Row[] = [{ key: 'web', kind: 'web', id: q, title: q, hint: 'Tarayıcıda ara' }];
  if (o.ai) tail.push({ key: 'zody', kind: 'zody', id: q, title: q, hint: 'Zody’ye sor' });
  const head: Row[] = [];
  const calc = calculate(q);
  const url = calc === null ? asUrl(q) : null;
  if (calc !== null) head.push({ key: 'calc', kind: 'calc', id: String(calc), title: formatResult(calc), hint: 'Sonuç' });
  if (url) head.push({ key: 'url', kind: 'url', id: url, title: q, hint: 'Adresi aç' });
  const hits: { row: Row; score: number }[] = [];
  for (const app of apps) {
    const v = score(app.name, q);
    if (v) hits.push({ score: v + 1, row: { key: `app:${app.id}`, kind: 'app', id: app.id, title: app.name, hint: app.note || 'Uygulama', app } });
  }
  for (const project of o.projects ?? []) {
    const v = score(project.name, q);
    if (v) hits.push({ score: v + 0.5, row: { key: `project:${project.name}`, kind: 'project', id: project.name, title: project.name, hint: 'Proje', project } });
  }
  for (const file of o.files ?? []) {
    const v = score(file.name, q);
    if (v) hits.push({ score: v, row: { key: `file:${file.id}`, kind: 'file', id: file.id, title: file.name, hint: fileHint(file, o.now ?? Date.now()), file } });
  }
  for (const p of SETTING_PAGES) {
    const v = !o.ai && AI_PAGES.includes(p.id) ? 0 : score(p.name, q);
    if (v) hits.push({ score: v, row: { key: `set:${p.id}`, kind: 'setting', id: p.id, title: p.name, hint: 'Zodyvel ayarı' } });
  }
  for (const { setting: s, score: v } of windowsHits(o.windows ?? [], q)) hits.push({ score: v, row: { key: `win:${s.id}`, kind: 'winset', id: s.id, title: s.name, hint: s.hint } });
  hits.sort((a, b) => b.score - a.score || a.row.title.length - b.row.title.length || collator.compare(a.row.title, b.row.title));
  return [...head, ...hits.slice(0, Math.max(0, o.max - head.length - tail.length)).map(h => h.row), ...tail];
}

// ───────────────────────────── şerit ─────────────────────────────

export interface ZodyLine {
  mood: ZodyMood;
  title: string;
  sub: string;
  /** Öne çıkan dışındaki oturumlar. */
  rows: SessionRow[];
  waiting: boolean;
}

const LINE_ROWS = 2;

/** Zody'nin cümlesi: önce bekleyenler, sonra çalışanlar. */
export function zodyLine(agents: readonly AgentSession[], now: number): ZodyLine {
  const { rows } = aiWidget(agents, [], now, 50);
  const lead = rows[0];
  if (!lead) return { mood: 'idle', title: 'Açık oturum yok', sub: 'Yeni oturum burada görünür', rows: [], waiting: false };
  const count = (tone: SessionRow['tone']) => rows.filter(r => r.tone === tone).length;
  const [wait, work] = [count('wait'), count('work')];
  const title = wait ? `${wait} oturum bekliyor` : work ? `${work} oturum çalışıyor` : lead.tone === 'error' ? 'Bir oturum hata verdi' : 'Oturumlar bitti';
  const sub = lead.status === 'waiting_approval' ? `${lead.project} onay istiyor` : lead.status === 'waiting_input' ? `${lead.project} cevap bekliyor` : `${lead.project}: ${lead.text}`;
  return { mood: lead.mood, title, sub, rows: rows.slice(1, 1 + LINE_ROWS), waiting: wait > 0 };
}

/** Küçük karonun iki satırı: en önemli sayı ve sahibi. */
export function zodyShort(agents: readonly AgentSession[], now: number): { title: string; sub: string } {
  const { rows } = aiWidget(agents, [], now, 50);
  const lead = rows[0];
  if (!lead) return { title: 'Sakin', sub: 'açık oturum yok' };
  const same = rows.filter(r => r.tone === lead.tone).length;
  const word = lead.tone === 'wait' ? 'bekliyor' : lead.tone === 'work' ? 'çalışıyor' : lead.tone === 'error' ? 'hata' : 'bitti';
  return { title: `${same} ${word}`, sub: same > 1 ? `${lead.project} ve ${same - 1} oturum` : lead.project };
}

/** Takvimin alt satırı: sıradaki plan, yoksa ilk açık iş. Kapalı modülün verisi kullanılmaz. */
export function dayLine(today: TodayData | null, on: Pick<Feeds, 'plans' | 'todos'>, now: Date): { title: string; sub: string; go: 'agenda' | 'todos' } | null {
  const next = on.plans && today ? nextPlan(today.events, now, { horizon: 14 }) : null;
  if (next) {
    const text = untilText(next, now);
    return { title: next.event.title, sub: text.charAt(0).toLocaleUpperCase('tr') + text.slice(1), go: 'agenda' };
  }
  const open = on.todos && today ? today.todos.filter(t => !t.done) : [];
  return open[0] ? { title: open[0].text, sub: open.length > 1 ? `${open.length} açık iş` : 'Tek iş kaldı', go: 'todos' } : null;
}

/** Parçanın konumu (0–1) ve süreleri; süre bilinmiyorsa null. */
export function progress(m: Pick<NowPlaying, 'positionMs' | 'durationMs' | 'updatedAt' | 'playing'>, now: number): { part: number; at: string; total: string } | null {
  if (m.durationMs <= 0) return null;
  const at = Math.min(m.durationMs, Math.max(0, m.positionMs + (m.playing ? now - m.updatedAt : 0)));
  const label = (ms: number) => {
    const s = Math.floor(ms / 1000);
    const h = Math.floor(s / 3600);
    const two = (n: number) => String(n).padStart(2, '0');
    return h ? `${h}:${two(Math.floor(s / 60) % 60)}:${two(s % 60)}` : `${Math.floor(s / 60)}:${two(s % 60)}`;
  };
  return { part: at / m.durationMs, at: label(at), total: label(m.durationMs) };
}
