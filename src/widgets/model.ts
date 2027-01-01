// Masaüstü widget'larının görünüm modelleri (W3): AI + limit ve Saat + sıradaki. Saf fonksiyonlar (testli);
// veri akışı data.svelte.ts'te. Kart hesapları Karşılama Ekranı kartlarıyla (lib/home.ts) ortaktır: iki yerde
// iki ayrı kural olmasın.
import { addDays, isoDay, minuteOf, monthGrid, nextPlan, occursOn, plansOn } from '../lib/agenda';
import { fixed, since } from '../lib/format';
import { aiCard, nextCard, type HomeCard, type HomeTone } from '../lib/home';
import { agoLabel, cardView, leftLabel, limitTone, STALE_MS, type CardView, type LimitTone } from '../lib/limits';
import { liveAgent } from '../lib/mood';
import type { AgentSession, AgentStatus, CalEvent, MeterState, NowPlaying, PlanAccount, Todo, ZodyMood } from '../lib/types';

/** İlk kurulumda görünen widget'lar, sırasıyla (Rust `settings.rs` `FIRST_WIDGETS`). `weather` listede durur ama yalnız
 *  Özellikler'de açılıp şehir seçilince çizilir (Stack süzer); yoksa hiç istek yok. */
export const FIRST_WIDGETS = ['ai', 'limit', 'clock', 'todos', 'music', 'timer', 'note', 'system', 'github', 'weather', 'calendar', 'water'] as const;
/** Göstergeler (gauges.ts): hepsi tek kartta ve her biri ayrı. Ekleme listelerinde kendi başlıkları altındadır. */
export const GAUGE_WIDGETS = ['gauges', 'gauge-cpu', 'gauge-gpu', 'gauge-ram', 'gauge-claude1', 'gauge-claude2', 'gauge-codex'] as const;
export type GaugeWidget = (typeof GAUGE_WIDGETS)[number];
export type WidgetId = (typeof FIRST_WIDGETS)[number] | GaugeWidget;
/** Bilinen bütün kimlikler (Rust `settings.rs` `WIDGET_IDS`). */
export const WIDGET_IDS: readonly WidgetId[] = [...FIRST_WIDGETS, ...GAUGE_WIDGETS];
export const isGaugeWidget = (id: WidgetId): id is GaugeWidget => (GAUGE_WIDGETS as readonly string[]).includes(id);

export const WIDGET_NAMES: Record<WidgetId, string> = {
  ai: 'AI durumu', limit: 'Claude limiti', clock: 'Saat', todos: 'Yapılacaklar', music: 'Müzik', timer: 'Sayaç', note: 'Not',
  system: 'Sistem', github: 'GitHub nöbeti', weather: 'Hava', calendar: 'Takvim', water: 'Su',
  gauges: 'Göstergeler', 'gauge-cpu': 'İşlemci göstergesi', 'gauge-gpu': 'Ekran kartı göstergesi', 'gauge-ram': 'Bellek göstergesi',
  'gauge-claude1': 'Claude göstergesi', 'gauge-claude2': 'İkinci Claude göstergesi', 'gauge-codex': 'Codex göstergesi',
};

/** Widget boyu elle verildiğinde (masaüstü) gösterilecek en çok satır; kart gerekirse içinde kayar. */
export const FILL_ROWS = 40;
/** Çekmecedeki oturum satırı sayısı; fazlası "+N oturum daha" olur. */
export const AI_ROWS = 3;

export interface SessionRow {
  id: string;
  tool: AgentSession['tool'];
  project: string;
  status: AgentStatus;
  tone: HomeTone;
  text: string;
  /** Zody'nin yüzü. */
  mood: ZodyMood;
  /** Durumun süresi: "4 dk", "şimdi". */
  ago: string;
  /** Öne çıkan oturumun cümlesi: "4 dk'dır cevabını bekliyor". */
  say: string;
}

export interface AiWidget {
  /** Öne çıkan oturum ve sayılar (Karşılama AI kartıyla aynı). */
  lead: Extract<HomeCard, { kind: 'ai' }>;
  rows: SessionRow[];
  /** Gösterilmeyen oturum sayısı. */
  more: number;
  /** Hesap başına limit kartları (veri olanlar). Boşsa özellik kapalı ya da veri yok. */
  limits: CardView[];
}

const RANK: Record<AgentStatus, number> = { waiting_approval: 0, waiting_input: 1, running: 2, error: 3, done: 4 };
const TONE: Record<AgentStatus, HomeTone> = { waiting_approval: 'wait', waiting_input: 'wait', running: 'work', error: 'error', done: 'done' };

const MOOD: Record<AgentStatus, ZodyMood> = { waiting_approval: 'attention', waiting_input: 'attention', running: 'working', error: 'error', done: 'done' };

/** Beklemenin ne kadardır sürdüğünü de söyler: "4 dk'dır onayını bekliyor", "2 saattir çalışıyor". */
function sayRow(a: AgentSession, now: number): string {
  const minutes = Math.max(0, Math.round((now - a.statusSince) / 60_000));
  const long = minutes < 1 ? '' : minutes < 60 ? `${minutes} dk'dır ` : `${Math.floor(minutes / 60)} saattir `;
  const past = minutes < 1 ? 'Şimdi ' : `${since(a.statusSince, now)} önce `;
  const text = a.status === 'waiting_approval' ? `${long}onayını bekliyor` : a.status === 'waiting_input' ? `${long}cevabını bekliyor` : a.status === 'running' ? (a.holding ? 'arka planda iş sürüyor' : `${long}çalışıyor`) : a.status === 'error' ? `${past}hata verdi` : `${past}bitti`;
  return text.charAt(0).toLocaleUpperCase('tr') + text.slice(1);
}

function rowText(a: AgentSession, now: number): string {
  switch (a.status) {
    case 'waiting_approval':
      return 'Onayını bekliyor';
    case 'waiting_input':
      return 'Cevabını bekliyor';
    case 'running':
      return a.step || 'Çalışıyor';
    case 'error':
      return `Hata · ${since(a.statusSince, now)}`;
    default:
      return `Bitti · ${since(a.statusSince, now)}`;
  }
}

export function aiWidget(agents: readonly AgentSession[], limits: readonly PlanAccount[], now: number, max = AI_ROWS): AiWidget {
  // Bayatlayan "çalışıyor" ada ile aynı kuralla "bekliyor"a döner (mood.ts liveAgent).
  const live = agents.map(a => liveAgent(a, now));
  const sorted = [...live].sort((a, b) => RANK[a.status] - RANK[b.status] || b.statusSince - a.statusSince);
  const rows = sorted.slice(0, max).map(a => ({ id: a.id, tool: a.tool, project: a.project, status: a.status, tone: TONE[a.status], text: rowText(a, now), mood: MOOD[a.status], ago: since(a.statusSince, now), say: sayRow(a, now) }));
  return {
    lead: aiCard(live, now) as Extract<HomeCard, { kind: 'ai' }>,
    rows,
    more: Math.max(0, sorted.length - max),
    limits: limits.map(a => cardView(a, now)).filter(c => c.state !== 'empty'),
  };
}

const MIN = 60_000;
const WINDOWS = { fiveHour: { name: '5 saat', length: 5 * 60 * MIN }, sevenDay: { name: 'Hafta', length: 7 * 24 * 60 * MIN } } as const;
/** Pencerenin başında hız ölçülmez: bir iki mesaj "hemen biter" dedirtir. */
const BURN_FROM = 0.04;

export interface LimitRow {
  key: string;
  account: string;
  /** "5 saat" ya da "Hafta". */
  span: string;
  week: boolean;
  /** Kalan yüzde (0–100). */
  left: number;
  tone: LimitTone;
  /** Pencerenin bitmesine kalan sürenin oranı (0..1): çubuktaki çizgi. Kalan hak çizginin gerisindeyse hızlı harcanıyor. */
  pace: number;
  /** "2 sa 13 dk" ya da "yenilendi". */
  reset: string;
  /** Bu hızla yenilenmeden önce bitecekse kalan ms. */
  burn: number | null;
  /** "17 dk sonra biter", "Yenilenene kadar yeter" ya da "Son bilinen, 35 dk önce". */
  say: string;
}

export interface LimitWidget {
  /** Hesap başına 5 saat, sonra hafta. */
  rows: LimitRow[];
  /** Küçük kartın iki satırı: iki hesap varsa 5 saatlikleri, tek hesapta iki penceresi. */
  small: LimitRow[];
  /** Hesap birden çoksa satırda hesabın adı da yazılır. */
  many: boolean;
  /** Kartın alt cümlesi: önce biteni söyler. */
  foot: string;
  /** Alt cümle uyarı mı. */
  hot: boolean;
}

/** AI aracı limitleri (lib/limits.ts ile aynı veri): kalan hak, yenilenme ve bu hızla ne zaman biteceği. Veri yoksa null. */
export function limitWidget(accounts: readonly PlanAccount[], now: number): LimitWidget | null {
  const rows: LimitRow[] = [];
  for (const a of accounts) {
    const stale = a.at > 0 && now - a.at > STALE_MS;
    for (const id of ['fiveHour', 'sevenDay'] as const) {
      const w = a[id];
      if (!w) continue;
      const { name, length } = WINDOWS[id];
      const base = { key: `${a.slot}${id}`, account: a.label.trim() || `${a.slot}. hesap`, span: name, week: id === 'sevenDay' };
      if (w.resetsAt <= now) {
        rows.push({ ...base, left: 100, tone: 'ok', pace: 1, reset: 'yenilendi', burn: null, say: 'Yenilendi' });
        continue;
      }
      // Hız, değerin okunduğu andaki duruma göre; kalan süre şimdiye göre.
      const at = Math.min(now, a.at || now);
      const gone = length - (w.resetsAt - at);
      const ends = w.pct > 0 && gone > length * BURN_FROM ? at + ((100 - w.pct) * gone) / w.pct : Infinity;
      const burn = !stale && w.pct < 100 && ends < w.resetsAt ? Math.max(MIN, ends - now) : null;
      const say = stale ? `Son bilinen, ${agoLabel(now - a.at)}` : w.pct >= 100 ? 'Hakkın bitti' : burn !== null ? `${leftLabel(burn)} sonra biter` : 'Yenilenene kadar yeter';
      rows.push({ ...base, left: Math.max(0, 100 - Math.round(w.pct)), tone: limitTone(w.pct), pace: Math.min(1, (w.resetsAt - now) / length), reset: leftLabel(w.resetsAt - now), burn, say });
    }
  }
  if (!rows.length) return null;
  const many = new Set(rows.map(r => r.account)).size > 1;
  const who = (r: LimitRow) => [many ? r.account : '', r.week ? 'haftalık hak' : many ? '' : '5 saatlik hak'].filter(Boolean).join(', ');
  const upper = (s: string) => s.charAt(0).toLocaleUpperCase('tr') + s.slice(1);
  const empty = rows.find(r => r.left === 0);
  const first = rows.filter(r => r.burn !== null).sort((a, b) => a.burn! - b.burn!)[0];
  const old = rows.every(r => r.say.startsWith('Son bilinen'));
  const five = rows.filter(r => !r.week);
  return {
    rows,
    small: (many && five.length > 1 ? five : rows).slice(0, 2),
    many,
    foot: old ? rows[0]!.say : empty ? `${upper(who(empty))} bitti, ${empty.reset} sonra yenilenir` : first ? `${upper(who(first))} bu hızla ${first.say}` : 'Bu hızla yenilenene kadar yeter',
    hot: !old && !!(empty || first),
  };
}

export interface ClockWidget {
  /** "14:05" */
  time: string;
  /** "Cuma, 18 Aralık" */
  date: string;
  next: Extract<HomeCard, { kind: 'next' }> | null;
}

const pad = (n: number) => String(n).padStart(2, '0');

export function clockWidget(now: number, events: CalEvent[] | null, todos: readonly Todo[] | null): ClockWidget {
  const d = new Date(now);
  const date = d.toLocaleDateString('tr-TR', { weekday: 'long', day: 'numeric', month: 'long' });
  const next = nextCard({ now, events, todos });
  return {
    time: `${pad(d.getHours())}:${pad(d.getMinutes())}`,
    date: date.charAt(0).toLocaleUpperCase('tr') + date.slice(1),
    next: next && next.kind === 'next' ? next : null,
  };
}

export interface PlanArc {
  key: string;
  /** Kadran derecesi (12 yönü 0, saat yönünde); `to` 360'ı aşabilir. */
  from: number;
  to: number;
}

/** Kısa plan da kadranda seçilsin. */
const ARC_MIN = 9;

/** Önümüzdeki 12 saatin planları kadranın dış halkasında (süren plan şimdiden başlar). İlki sıradakidir. */
export function planArcs(now: number, events: CalEvent[]): PlanArc[] {
  const d = new Date(now);
  const minute = d.getHours() * 60 + d.getMinutes();
  const today = isoDay(d);
  const out: PlanArc[] = [];
  for (const [day, shift] of [[today, 0], [addDays(today, 1), 1440]] as const) {
    for (const e of plansOn(events, day)) {
      const start = minuteOf(e.time);
      if (start === null) continue;
      const a = Math.max(start + shift, minute);
      const b = Math.min(start + shift + Math.max(e.minutes ?? 0, 1), minute + 720);
      if (b <= a || a >= minute + 720) continue;
      const from = (a % 720) / 2;
      out.push({ key: `${day} ${e.id}`, from, to: from + Math.max((b - a) / 2, ARC_MIN) });
    }
  }
  return out;
}

export interface CalendarWidget {
  /** "Cumartesi" */
  weekday: string;
  day: number;
  /** "Aralık" */
  month: string;
  /** Bugünün bitmemiş planları, en çok CAL_PLANS. */
  plans: { id: number; title: string; time: string; color: string; length: string }[];
  /** Bugün plan kalmadıysa bir hafta içindeki ilk plan: "Yarın 21:30". */
  soon: { id: number; title: string; time: string } | null;
  /** Pazartesiden başlayan haftalar; ayın dışındaki boş son haftalar atılır. */
  cells: { date: string; day: number; inside: boolean; today: boolean; busy: boolean }[];
  /** Bu hafta, pazartesiden (orta karttaki şerit). */
  week: { date: string; day: number; today: boolean; busy: boolean }[];
}

export const CAL_DAYS = ['Pzt', 'Sal', 'Çar', 'Per', 'Cum', 'Cmt', 'Paz'] as const;
/** Takvim kartında en çok bu kadar plan. */
export const CAL_PLANS = 5;

export function calendarWidget(now: number, events: CalEvent[]): CalendarWidget {
  const d = new Date(now);
  const today = isoDay(d);
  const name = (opt: Intl.DateTimeFormatOptions) => {
    const text = d.toLocaleDateString('tr-TR', opt);
    return text.charAt(0).toLocaleUpperCase('tr') + text.slice(1);
  };
  const minute = d.getHours() * 60 + d.getMinutes();
  const plans = plansOn(events, today)
    .filter(e => {
      const start = minuteOf(e.time);
      return start === null || start + (e.minutes ?? 0) >= minute;
    })
    .slice(0, CAL_PLANS)
    .map(e => ({ id: e.id, title: e.title, time: e.time ?? 'Gün boyu', color: e.color ?? '', length: e.time && e.minutes ? leftLabel(e.minutes * MIN) : '' }));
  const next = plans.length ? null : nextPlan(events.filter(e => e.repeat !== 'daily'), d, { horizon: 7 });
  const soon = next && next.date !== today ? { id: next.event.id, title: next.event.title, time: `${next.date === addDays(today, 1) ? 'Yarın' : CAL_DAYS[(new Date(`${next.date}T12:00`).getDay() + 6) % 7]!}${next.event.time ? ` ${next.event.time}` : ''}` } : null;
  const cells = monthGrid(d.getFullYear(), d.getMonth()).map(date => ({
    date,
    day: Number(date.slice(8)),
    inside: date.slice(0, 7) === today.slice(0, 7),
    today: date === today,
    busy: events.some(e => occursOn(e, date) && (e.repeat ?? 'none') === 'none'),
  }));
  const monday = addDays(today, -((d.getDay() + 6) % 7));
  const week = Array.from({ length: 7 }, (_, i) => addDays(monday, i)).map(date => ({ date, day: Number(date.slice(8)), today: date === today, busy: events.some(e => occursOn(e, date) && (e.repeat ?? 'none') === 'none') }));
  while (!cells.slice(-7).some(c => c.inside)) cells.length -= 7;
  return { weekday: name({ weekday: 'long' }), day: d.getDate(), month: name({ month: 'long' }), plans, soon, cells, week };
}

/** Bir sonraki dakika başına kalan ms (saat widget'ı dakikada bir tazelenir; saniye yok). */
export function untilNextMinute(now: number): number {
  return 60_000 - (now % 60_000) + 50;
}

/** Yapılacaklar widget'ında en çok bu kadar iş görünür; fazlası "+N iş daha" olur. */
export const TODO_ROWS = 5;

export interface TodosWidget {
  rows: Todo[];
  /** Görünmeyen açık iş sayısı. */
  more: number;
  open: number;
  done: number;
}

/** Açık işler eklenme sırasıyla, ardından (yer kalırsa) bitenler. Tıklayınca işaretlenir (arayüzde). */
export function todosWidget(todos: readonly Todo[], max = TODO_ROWS): TodosWidget {
  const open = todos.filter(t => !t.done);
  const done = todos.filter(t => t.done);
  const rows = [...open, ...done].slice(0, max);
  return { rows, more: Math.max(0, open.length - rows.filter(t => !t.done).length), open: open.length, done: done.length };
}

export interface MusicWidget {
  title: string;
  artist: string;
  app: string;
  playing: boolean;
  canPrev: boolean;
  canToggle: boolean;
  canNext: boolean;
}

/** Çalan yoksa null. Konum çubuğu yok: kapak ve başlık sabit, saniyelik güncelleme gerekmez. */
export function musicWidget(now: NowPlaying | null): MusicWidget | null {
  if (!now) return null;
  return {
    title: now.title || 'Bilinmeyen parça',
    artist: now.artist,
    app: now.app,
    playing: now.playing,
    canPrev: now.canPrev,
    canToggle: now.canToggle,
    canNext: now.canNext,
  };
}

export interface TimerWidget {
  id: number;
  name: string;
  /** "#5b9cff" ya da boş (vurgu rengi). */
  color: string;
  running: boolean;
  /** Süre doldu (kalan 0, çalışmıyor). */
  finished: boolean;
  /** Kalan süre ms. */
  leftMs: number;
  /** "24:10" ya da "1:05:00". */
  label: string;
  /** Kalan oran 0..1 (çubuk `scaleX`). */
  left: number;
  minutes: number;
  rounds: number;
}

/** "24:10" (1 saat ve üstü "1:05:00"). Üste yuvarlar: 0'a ancak bitince iner. */
export function clockLabel(ms: number): string {
  const total = Math.max(0, Math.ceil(ms / 1000));
  const h = Math.floor(total / 3600);
  const m = Math.floor((total % 3600) / 60);
  const s = total % 60;
  return h ? `${h}:${pad(m)}:${pad(s)}` : `${pad(m)}:${pad(s)}`;
}

/** Gösterilecek Zodymetre: çalışan varsa ilki, yoksa ilk Zodymetre (Pomodoro/sayaç). Yoksa null. */
export function timerWidget(meters: readonly MeterState[], now: number): TimerWidget | null {
  const meter = meters.find(m => m.endsAt !== null) ?? meters[0];
  if (!meter) return null;
  const full = meter.minutes * 60_000;
  const running = meter.endsAt !== null;
  const leftMs = running ? Math.max(0, meter.endsAt! - now) : meter.leftMs;
  return {
    id: meter.id,
    name: meter.name,
    color: meter.color,
    running,
    finished: !running && leftMs === 0,
    leftMs,
    label: clockLabel(leftMs),
    left: full > 0 ? Math.min(1, leftMs / full) : 0,
    minutes: meter.minutes,
    rounds: meter.day ? meter.rounds : 0,
  };
}

/** Kadrandaki dilim (derece): tam tur bir saattir, daha uzun Zodymetre'de kendi süresi. */
export function timerSweep(leftMs: number, minutes: number): number {
  return Math.min(360, (leftMs / (Math.max(60, minutes) * MIN)) * 360);
}

/** Not metninin satırları (önizleme ve testler). Boş/yalnız boşluksa null. */
export function noteWidget(note: string | undefined | null): string[] | null {
  const lines = (note ?? '')
    .split(/\r?\n/)
    .map(l => l.trim())
    .filter(Boolean)
    .slice(0, 8);
  return lines.length ? lines : null;
}

/** Derece neden yok (Rust `NoTemp`): işlemcinin sensörü aranıyor, ekran kartı uyuyor, bilgisayar ya da kart vermiyor, HWiNFO veriyordu ama kesildi. */
export type NoTemp = 'searching' | 'asleep' | 'missing' | 'lost';

/** Rust `system://widget` yükü (system.rs `SystemLoad`; widget'a giden kısmı). */
export interface WidgetLoad {
  cpu: number;
  ramUsedGb: number;
  ramTotalGb: number;
  gpu?: number | null;
  gpus?: { name: string; util: number; vramUsedGb: number; vramTotalGb: number; temp?: number; hot?: boolean; noTemp?: NoTemp; rail?: boolean }[];
  /** Sıcaklıklar (°C) yalnız çekmece ya da masaüstü `widgets_system` çağrısında `temps: true` dediyse gelir. Değer yoksa alan da yok,
   *  nedeni `cpuNoTemp` ve `noTemp` ile gelir. */
  cpuTemp?: number;
  cpuHot?: boolean;
  cpuNoTemp?: NoTemp;
  /** Windows'un verdiği ham ad: "AMD Ryzen 5 6600H with Radeon Graphics". */
  cpuName?: string;
}

export interface SystemRow {
  key: string;
  label: string;
  /** 0–100 (çubuk genişliği için). */
  pct: number;
  /** Sağdaki metin: "%34" ya da "8,1 / 15,8 GB". */
  value: string;
  /** Alt satır (kart adı, VRAM). */
  sub?: string;
  hot: boolean;
  /** Derece, varsa: "62°". */
  temp?: string;
  /** Derece sınırına ulaştı (Rust söyler, rayla aynı). */
  heated?: boolean;
}

/** Derecenin satırdaki yazısı; değer yoksa alan da yok. */
const heat = (temp?: number, hot?: boolean): Pick<SystemRow, 'temp' | 'heated'> => (temp === undefined ? {} : { temp: `${Math.round(temp)}°`, heated: !!hot });

/** Bir satırın "sıcak" eşiği: çubuk uyarı rengine döner. */
export const HOT_PCT = 90;
/** M boyutta en çok bu kadar kart gösterilir (dizüstünde tümleşik + ayrı). */
export const GPU_ROWS = 2;

const pct = (n: number) => Math.min(100, Math.max(0, Math.round(n)));
const gb = (n: number) => fixed(n, 1);

/** "NVIDIA GeForce RTX 4060 Laptop GPU" → "GeForce RTX 4060 Laptop", "Intel(R) UHD Graphics" → "Intel UHD" (satıra sığsın). */
export function gpuLabel(name: string): string {
  return (
    name
      .replace(/\((R|TM)\)/gi, '')
      .replace(/^(NVIDIA|AMD)\s+/i, '')
      .replace(/\s+(GPU|Graphics)$/i, '')
      .replace(/\s+/g, ' ')
      .trim() || 'GPU'
  );
}

/** Sistem kartının satırları: CPU, RAM, GPU (her kart için; VRAM alt satırda). Yük yoksa null. */
export function systemWidget(load: WidgetLoad | null): SystemRow[] | null {
  if (!load) return null;
  const rows: SystemRow[] = [];
  const cpu = pct(load.cpu);
  rows.push({ key: 'cpu', label: 'CPU', pct: cpu, value: `%${cpu}`, hot: cpu >= HOT_PCT, ...heat(load.cpuTemp, load.cpuHot) });
  const ram = load.ramTotalGb > 0 ? pct((load.ramUsedGb / load.ramTotalGb) * 100) : 0;
  rows.push({
    key: 'ram',
    label: 'RAM',
    pct: ram,
    value: `%${ram}`,
    sub: `${gb(load.ramUsedGb)} / ${gb(load.ramTotalGb)} GB`,
    hot: ram >= HOT_PCT,
  });
  const cards = (load.gpus ?? []).slice(0, GPU_ROWS);
  if (cards.length) {
    cards.forEach((g, i) => {
      const util = pct(g.util);
      const vram = g.vramTotalGb > 0 ? `${gb(g.vramUsedGb)} / ${gb(g.vramTotalGb)} GB VRAM` : '';
      rows.push({
        key: `gpu${i}`,
        label: cards.length > 1 ? `GPU ${i + 1}` : 'GPU',
        pct: util,
        value: `%${util}`,
        sub: [gpuLabel(g.name), vram].filter(Boolean).join(' · '),
        hot: util >= HOT_PCT,
        ...heat(g.temp, g.hot),
      });
    });
  } else if (load.gpu != null) {
    const util = pct(load.gpu);
    rows.push({ key: 'gpu0', label: 'GPU', pct: util, value: `%${util}`, hot: util >= HOT_PCT });
  }
  return rows;
}

/** Grafikte saklanan ölçüm: 2 saniyede bir gelir, 60 tanesi son iki dakikadır. */
export const HISTORY = 60;

/** Yeni ölçümü grafiklerin sonuna ekler; kalkan satırın geçmişi atılır. */
export function pushHistory(old: Readonly<Record<string, readonly number[]>>, rows: readonly SystemRow[]): Record<string, number[]> {
  return Object.fromEntries(rows.map(r => [r.key, [...(old[r.key] ?? []), r.pct].slice(-HISTORY)]));
}

/** 100×100 kutuda çizgi; son ölçüm sağ kenardadır, dolana kadar solda boşluk kalır. Tek ölçüm düz kısa çizgi olur. */
export function sparkPath(values: readonly number[]): string {
  const step = 100 / (HISTORY - 1);
  const list = values.length === 1 ? [values[0]!, values[0]!] : values;
  return list.map((v, i) => `${i ? 'L' : 'M'}${(100 - (list.length - 1 - i) * step).toFixed(1)} ${(96 - v * 0.92).toFixed(1)}`).join('');
}
