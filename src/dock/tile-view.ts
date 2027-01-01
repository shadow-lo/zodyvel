// Dock karosunun içerik kararları: hangi yazı, ne kadar dolu, şu an gerekli mi. Saf, testli (tests/dock-tile-view.test.ts).
// Dock.svelte canlı veriyi, ayar paneli örnek veriyi aynı biçimde (`TileData`) verir; panel penceresi böylece canlı
// verinin komut izinlerini almaz. Dock'a oturum, depo ya da proje adı hiç gelmez: yalnız sayılar ve durumlar.
import { minuteOf } from '../lib/agenda';
import { cardView, leftLabel, type LimitTone } from '../lib/limits';
import { widgetOn, type Part } from '../lib/parts';
import { type CalEvent, type MeterState, type NowPlaying, type PlanAccount, type Settings, type Todo } from '../lib/types';
import { githubWidget, weatherWidget, type GithubTone, type NobetData, type WeatherData } from '../widgets/extra';
import { calendarWidget, systemWidget, timerWidget, todosWidget, type WidgetLoad } from '../widgets/model';
import type { TileId } from './tiles';
import type { DockZody } from './zody';

export interface TileData {
  /** Dakikada bir değişir. */
  readonly now: number;
  readonly zody: DockZody;
  readonly limits: readonly PlanAccount[];
  readonly music: NowPlaying | null;
  readonly artUrl: string | null;
  readonly weather: WeatherData | null;
  readonly glasses: number;
  readonly waterGoal: number;
  /** Suyun gün aralığı (saat). */
  readonly waterFrom: number;
  readonly waterTo: number;
  readonly load: WidgetLoad | null;
  /** Son bir dakikanın CPU yüzdeleri, eskiden yeniye. */
  readonly cpu: readonly number[];
  readonly todos: readonly Todo[];
  readonly meters: readonly MeterState[];
  readonly events: readonly CalEvent[];
  readonly nobet: NobetData | null;
}

/** Karoya tıklanınca istenen iş (Dock.svelte yapar). */
export type TileAct = 'press' | 'toggle' | 'prev' | 'next' | 'drink' | 'undo' | 'todo' | 'timer';

/** Grafikte tutulan ölçüm sayısı: 2 saniyede bir, yaklaşık bir dakika. */
export const CPU_KEEP = 30;

export interface Lines {
  a: string;
  b: string;
}

/** Zody karosunun iki satırı: en acil olan üstte. */
export function aiLines(z: DockZody): Lines {
  const running = z.dots.filter(d => d === 'running').length;
  const count = z.sessions > 0 ? `${z.sessions} oturum açık` : 'Açık oturum yok';
  const work = running > 0 ? `${running} iş çalışıyor` : count;
  if (z.approvals > 0 || z.state === 'approval') return { a: `${Math.max(1, z.approvals)} onay bekliyor`, b: work };
  if (z.state === 'error') return { a: 'Bir işte hata var', b: work };
  if (running > 0) return { a: work, b: count };
  if (z.state === 'done') return { a: 'İş bitti', b: count };
  return { a: 'Zody boşta', b: count };
}

/** Kalan kullanım hakkı: en son kullanılan hesabın iki penceresi. Veri yoksa null. */
export function limitRows(accounts: readonly PlanAccount[], now: number): { label: string; left: number; tone: LimitTone; title: string }[] | null {
  const last = [...accounts].sort((a, b) => b.at - a.at)[0];
  if (!last) return null;
  const view = cardView(last, now);
  const rows = [['5 sa', view.five], ['Hafta', view.week]] as const;
  const known = rows.flatMap(([label, w]) => (w ? [{ label, left: w.left, tone: w.tone, title: w.title }] : []));
  return known.length ? known : null;
}

/** Yapılacaklarda biten oran (0..1); hiç iş yoksa 0. */
export function doneShare(todos: readonly Todo[]): number {
  return todos.length ? todos.filter(t => t.done).length / todos.length : 0;
}

export interface GithubTile extends Lines {
  /** Kırmızı, sarı, yeşil sayıları. */
  counts: { tone: GithubTone; n: number }[];
  /** Alt kenardaki şerit: her haber bir parça. */
  bars: GithubTone[];
  tone: GithubTone;
}
export function githubTile(d: NobetData | null): GithubTile {
  const w = githubWidget(d);
  if (!d || !d.on) return { a: d ? 'Nöbet kapalı' : 'GitHub', b: d ? "Ayarlar'dan aç" : 'Okunuyor', counts: [], bars: [], tone: 'idle' };
  const counts = [
    { tone: 'bad' as const, n: d.ciRedCount },
    { tone: 'warn' as const, n: d.reviews + d.local },
    { tone: 'ok' as const, n: d.newForks + d.pushedForks + d.newIssues + d.newPulls },
  ];
  const first = w.rows[0];
  return {
    a: first?.text ?? (d.looked ? 'Her şey sakin' : 'Henüz bakılmadı'),
    b: w.rows.length > 2 ? `${w.rows.length - 1} haber daha` : (w.rows[1]?.text ?? (d.looked ? w.note : 'Birazdan bakar')),
    counts,
    bars: w.rows.map(r => r.tone),
    tone: w.tone,
  };
}

export interface CalendarTile extends Lines {
  day: number;
  /** "Sal" */
  short: string;
  /** Küçük boydaki tek satır: "16:00 Toplantı". */
  line: string;
}
const DAY = ['Paz', 'Pzt', 'Sal', 'Çar', 'Per', 'Cum', 'Cmt'];
export function calendarTile(now: number, events: readonly CalEvent[]): CalendarTile {
  const w = calendarWidget(now, [...events]);
  const d = new Date(now);
  const head = { day: w.day, short: DAY[d.getDay()]! };
  // Saatli plan gün boyu olandan önce söylenir.
  const plan = w.plans.find(p => p.time.includes(':')) ?? w.plans[0];
  if (plan) {
    const left = untilPlan(now, plan.time);
    return { ...head, a: plan.title, b: left === null ? plan.time : left > 0 ? `${plan.time}, ${leftLabel(left * 60_000)} sonra` : `${plan.time}, sürüyor`, line: `${plan.time} ${plan.title}` };
  }
  if (w.soon) return { ...head, a: w.soon.title, b: w.soon.time, line: w.soon.title };
  return { ...head, a: 'Bugün boş', b: 'Yaklaşan plan yok', line: 'Bugün boş' };
}
/** Plana kalan dakika (başladıysa 0 ya da eksi); saatsizse null. */
function untilPlan(now: number, time: string): number | null {
  const start = minuteOf(time.includes(':') ? time : null);
  const d = new Date(now);
  return start === null ? null : start - (d.getHours() * 60 + d.getMinutes());
}

/** Yükün "yüksek" sayılması: açılma eşiği kapanma eşiğinden yüksek, karo sınırda yanıp sönmez. Bellek çoğu bilgisayarda
 *  zaten doludur, eşiği daha yüksek. */
export function isHot(load: WidgetLoad | null, was: boolean): boolean {
  const rows = systemWidget(load);
  if (!rows) return was;
  return rows.some(r => r.pct >= (r.key === 'ram' ? (was ? 85 : 93) : was ? 70 : 85));
}

/** "Yalnız gerekince" seçiliyken karo şu an görünmeli mi. `hot`: `isHot` sonucu. */
export function needed(id: TileId, d: TileData, hot: boolean): boolean {
  switch (id) {
    case 'ai':
      return d.zody.sessions > 0 || d.zody.approvals > 0;
    case 'music':
      return d.music?.playing ?? false;
    case 'water':
      return d.glasses < d.waterGoal;
    case 'system':
      return hot;
    case 'todos':
      return d.todos.some(t => !t.done);
    case 'timer': {
      const t = timerWidget(d.meters, d.now);
      return !!t && (t.running || t.finished);
    }
    case 'github':
      return githubTile(d.nobet).bars.length > 0;
    case 'calendar':
      return calendarWidget(d.now, [...d.events]).plans.some(p => (untilPlan(d.now, p.time) ?? Infinity) <= 60);
    default:
      return true;
  }
}

/** Yüzdelerden alan ve çizgi yolu (`w`×`h` kutuda, üstte `top` pay). En az iki ölçüm gerekir. */
export function areaPath(values: readonly number[], w: number, h: number, top = 2, max = 100): { area: string; line: string } | null {
  if (values.length < 2) return null;
  const y = (v: number) => (top + (h - top) * (1 - Math.min(1, Math.max(0, v / max)))).toFixed(1);
  const line = `M${values.map((v, i) => `${((i * w) / (values.length - 1)).toFixed(1)} ${y(v)}`).join('L')}`;
  return { line, area: `${line}L${w} ${h}L0 ${h}z` };
}

/** Önümüzdeki 12 saatin sıcaklık eğrisi (hava karosunun zemini); saatlik veri yoksa null. */
export function warmthPath(w: WeatherData | null, width: number, h: number): string | null {
  const temps = (w?.hourly ?? []).slice(0, 13).map(x => x.temp);
  if (temps.length < 13) return null;
  const lo = Math.min(...temps);
  const span = Math.max(4, Math.max(...temps) - lo);
  return areaPath(temps.map(t => 18 + ((t - lo) / span) * 45), width, h, 0)?.area ?? null;
}

/** Fare üstündeki açıklama ve ekran okuyucu metni. */
export function tileTitle(id: TileId, d: TileData): string {
  switch (id) {
    case 'ai': {
      const t = aiLines(d.zody);
      const left = limitRows(d.limits, d.now)?.map(r => `${r.label} %${r.left}`).join(', ');
      return `${t.a}, ${t.b.toLocaleLowerCase('tr')}${left ? ` · Kalan hak: ${left}` : ''}`;
    }
    case 'music':
      return d.music ? [d.music.title, d.music.artist].filter(Boolean).join(' · ') : 'Çalan yok';
    case 'weather': {
      const w = weatherWidget(d.weather);
      return w ? `${w.city}: ${w.temp}, ${w.label}` : 'Hava';
    }
    case 'water':
      return `Su: ${d.glasses}/${d.waterGoal}`;
    case 'system':
      return systemWidget(d.load)?.map(r => `${r.label} ${r.value}`).join(', ') ?? 'Sistem';
    case 'todos': {
      const next = todosWidget(d.todos, 1).rows[0];
      return next && !next.done ? `Sıradaki: ${next.text}` : 'Yapılacaklar';
    }
    case 'timer':
      return timerWidget(d.meters, d.now)?.name ?? 'Sayaç';
    case 'github': {
      const g = githubTile(d.nobet);
      return `${g.a}, ${g.b.toLocaleLowerCase('tr')}`;
    }
    case 'calendar': {
      const c = calendarTile(d.now, d.events);
      return `${c.a}, ${c.b}`;
    }
  }
}

/** Modülü kapalı olduğu için Dock'ta görünmeyen karolar ve nedeni (ayar paneli ve Ayarlar › Dock). */
export function missingTiles(s: Settings | undefined): Partial<Record<TileId, string>> {
  if (!s) return {};
  const on = (id: Part) => widgetOn(s, id);
  return {
    ...(on('agents') ? {} : { ai: 'AI modülü kapalı.' }),
    ...(on('music') ? {} : { music: 'Müzik modülü kapalı.' }),
    ...(on('weather') && s.features.weatherCity ? {} : { weather: 'Hava durumu kapalı ya da şehir seçilmedi.' }),
    ...(on('water') ? {} : { water: 'Su ve mola kapalı.' }),
    ...(on('system') ? {} : { system: 'Sistem modülü kapalı.' }),
    ...(on('todos') ? {} : { todos: 'Yapılacaklar modülü kapalı.' }),
    ...(on('meters') ? {} : { timer: 'Zodymetre modülü kapalı.' }),
    ...(on('agenda') ? {} : { calendar: 'Ajanda modülü kapalı.' }),
  };
}

/** Ayar panelindeki önizlemelerin örnek verisi. */
export function sampleData(now = Date.now()): TileData {
  const at = new Date(now);
  const date = `${at.getFullYear()}-${String(at.getMonth() + 1).padStart(2, '0')}-${String(at.getDate()).padStart(2, '0')}`;
  const temps = [9, 10, 11, 12, 12, 11, 10, 10, 9, 8, 8, 8, 7, 7];
  return {
    now: new Date(at.getFullYear(), at.getMonth(), at.getDate(), 14, 40).getTime(),
    zody: { dots: ['waiting_approval', 'running', 'running'], sessions: 3, approvals: 1, music: false, state: 'approval', next: null },
    limits: [{ slot: 1, label: '', dir: '', entry: 'cli', at: now, fiveHour: { pct: 38, resetsAt: now + 8_000_000 }, sevenDay: { pct: 61, resetsAt: now + 300_000_000 } }],
    music: { title: 'Gece Yolculuğu', artist: 'Örnek Sanatçı', app: 'Müzik', playing: true, positionMs: 0, durationMs: 0, updatedAt: 0, artId: null, canToggle: true, canNext: true, canPrev: true, canSeek: false, demo: true },
    artUrl: null,
    weather: { city: 'İzmir', temp: 9, feels: 7, code: 2, isDay: true, wind: 14, min: 5, max: 12, rain: 20, days: [], hourly: temps.map((temp, i) => ({ time: `${date}T${String((14 + i) % 24).padStart(2, '0')}:00`, temp, code: 2 })), at: now, stale: false },
    glasses: 4,
    waterGoal: 8,
    waterFrom: 9,
    waterTo: 21,
    load: { cpu: 34, ramUsedGb: 9.2, ramTotalGb: 15.8, gpu: 41 },
    cpu: [22, 26, 21, 34, 41, 37, 30, 28, 45, 58, 49, 38, 33, 30, 36, 42, 37, 31, 29, 34],
    todos: [
      { id: 1, text: 'Sürüm notlarını yaz', done: false, tag: '' },
      { id: 2, text: 'Faturayı öde', done: false, tag: '' },
      { id: 3, text: 'Market', done: true, tag: '' },
    ],
    meters: [{ id: 1, name: 'Okuma', color: '', sound: false, minutes: 25, endsAt: null, leftMs: 16 * 60_000, day: '', rounds: 0, doneMs: 0 }],
    events: [{ id: 1, date, time: '16:00', title: 'Tasarım toplantısı', minutes: 60 }],
    nobet: { on: true, looked: true, daysAgo: 0, ciRed: [], ciRedCount: 1, reviews: 2, newForks: 1, pushedForks: 0, newIssues: 0, newPulls: 0, local: 0 },
  };
}
