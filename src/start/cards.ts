// Kalan hak, Bugünkü iş, Değişiklikler, Sayaç ve Bilgisayar karolarının metni ve sayıları. Saf hesap, testli
// (tests/start-cards.test.ts); hesabın aslı masaüstü widget'larıyla ortak (widgets/model.ts), çizen WidgetBody ve parçaları.
import type { LimitTone } from '../lib/limits';
import type { MeterState, PlanAccount } from '../lib/types';
import { DAY_SHORT, hours } from '../lib/usage';
import { limitWidget, systemWidget, timerWidget, type LimitRow, type TimerWidget, type WidgetLoad } from '../widgets/model';

const num = (n: number) => n.toLocaleString('tr-TR');

/** Çubuklu satır; `part` 0..1. */
export interface Bar {
  key: string;
  name: string;
  value: string;
  part: number;
  tone: LimitTone;
}

/** Küçük karonun ve büyük başlığın metni. */
export interface Line {
  title: string;
  sub: string;
}

// ───────────────────────────── Kalan hak ─────────────────────────────

export interface LimitCard extends Line {
  part: number;
  tone: LimitTone;
  /** "2 sa 13 dk sonra biter", "Yenilenene kadar yeter". */
  say: string;
  reset: string;
  /** Orta boyun iki satırı. */
  rows: Bar[];
  /** Büyük boyda büyük sayının altındaki öbür satırlar. */
  rest: Bar[];
}

/** Önce 5 saatlik hakkı en az kalan hesap; hiç veri yoksa null. */
export function limitCard(accounts: readonly PlanAccount[] | null, now: number): LimitCard | null {
  const view = accounts && limitWidget(accounts, now);
  if (!view) return null;
  const bar = (r: LimitRow): Bar => ({ key: r.key, name: view.many ? `${r.account}, ${r.span.toLocaleLowerCase('tr')}` : r.span, value: `%${r.left}`, part: r.left / 100, tone: r.tone });
  const five = view.rows.filter(r => !r.week);
  const main = [...(five.length ? five : view.rows)].sort((a, b) => a.left - b.left)[0]!;
  const kind = main.week ? 'haftalık hak' : '5 saatlik hak';
  return {
    title: `%${main.left}`,
    sub: view.many ? `${main.account}, ${main.week ? 'hafta' : '5 saat'}` : kind,
    part: main.left / 100,
    tone: main.tone,
    say: main.say,
    reset: main.reset === 'yenilendi' ? '' : `${main.reset} sonra yenilenir`,
    rows: view.small.map(bar),
    // Büyük sayının kendi haftası başta.
    rest: view.rows.filter(r => r !== main).sort((a, b) => Number(b.account === main.account) - Number(a.account === main.account)).slice(0, 2).map(bar),
  };
}

// ───────────────────────────── Bugünkü iş ─────────────────────────────

/** Rust usage::Work: yalnız sayılar. */
export interface Work {
  activeMs: number;
  files: number;
  added: number;
  removed: number;
  /** Son yedi günün aktif süresi, eskiden bugüne. */
  days: number[];
}

export interface WorkCard extends Line {
  /** Orta boyun alt satırı. */
  lines: string;
  /** Büyük boyun alt satırı. */
  detail: string;
  days: { name: string; part: number; today: boolean }[];
}

export function workCard(w: Work, now: Date): WorkCard {
  const most = Math.max(1, ...w.days);
  const changed = w.added || w.removed;
  return {
    title: hours(w.activeMs),
    sub: 'AI ile bugün',
    lines: w.added ? `${num(w.added)} satır eklendi` : w.removed ? `${num(w.removed)} satır silindi` : 'Değişen satır yok',
    detail: changed ? `${num(w.files)} dosyada ${num(w.added)} satır eklendi, ${num(w.removed)} silindi` : 'Bugün değişen satır yok',
    days: w.days.map((ms, i) => {
      const back = w.days.length - 1 - i;
      return { name: DAY_SHORT[(((now.getDay() - back) % 7) + 7) % 7]!, part: ms / most, today: back === 0 };
    }),
  };
}

// ───────────────────────────── Değişiklikler ─────────────────────────────

/** Rust localgit::Counts: depo adı ve sayılar. */
export interface Changes {
  /** Bilgisayarda Git var mı. */
  git: boolean;
  repos: { name: string; changes: number; ahead: number; failed: boolean }[];
}

export interface ChangesCard extends Line {
  rows: { name: string; value: string }[];
}

export function changesCard(c: Changes): ChangesCard {
  if (!c.git) return { title: 'Git yok', sub: 'bu bilgisayarda bulunamadı', rows: [] };
  if (!c.repos.length) return { title: 'Depo yok', sub: 'Ayarlar’dan klasör ekle', rows: [] };
  const failed = c.repos.filter(r => r.failed).length;
  const busy = c.repos.filter(r => !r.failed && (r.changes || r.ahead)).sort((a, b) => b.changes - a.changes || b.ahead - a.ahead);
  const files = busy.reduce((sum, r) => sum + r.changes, 0);
  const ahead = busy.reduce((sum, r) => sum + r.ahead, 0);
  const rows = busy.map(r => ({ name: r.name, value: r.changes ? `${num(r.changes)} dosya${r.ahead ? `, ${num(r.ahead)} commit` : ''}` : `${num(r.ahead)} commit gönderilmedi` }));
  if (files) return { title: `${num(files)} dosya`, sub: 'commit bekliyor', rows };
  if (ahead) return { title: `${num(ahead)} commit`, sub: 'gönderilmedi', rows };
  // Okunamayan depo "temiz" sayılmaz.
  if (failed) return { title: 'Okunamadı', sub: `${failed} depoya bakılamadı`, rows };
  return { title: 'Temiz', sub: 'gönderilmemiş iş yok', rows };
}

// ───────────────────────────── Sayaç ─────────────────────────────

export interface TimerCard extends Line {
  /** null: hiç sayaç yok, başlatınca 25 dakikalık bir tane kurulur. */
  id: number | null;
  running: boolean;
  part: number;
  color: string;
  name: string;
  /** Düğmenin adı. */
  act: string;
}

export function timerCard(meters: readonly MeterState[], now: number): TimerCard {
  const t: TimerWidget | null = timerWidget(meters, now);
  if (!t) return { id: null, title: '25:00', sub: '25 dakika', name: 'Sayaç', running: false, part: 1, color: '', act: '25 dakikalık sayacı başlat' };
  return { id: t.id, title: t.finished ? 'Bitti' : t.label, sub: `${t.name}, ${t.minutes} dakika`, name: t.name, running: t.running, part: t.left, color: t.color, act: t.running ? 'Duraklat' : t.finished ? 'Yeniden başlat' : 'Başlat' };
}

// ───────────────────────────── Bilgisayar ─────────────────────────────

const toneOf = (hot: boolean): LimitTone => (hot ? 'bad' : 'ok');

/** CPU, ekran kartları, bellek; ölçüm daha gelmediyse null. */
export function systemBars(load: WidgetLoad | null): Bar[] | null {
  const rows = systemWidget(load);
  if (!rows) return null;
  const bars = rows.map(r => ({ key: r.key, name: r.key === 'ram' ? 'Bellek' : r.key === 'cpu' ? 'CPU' : r.label.replace('GPU', 'Ekran kartı'), value: r.key === 'ram' ? r.sub! : r.value, part: r.pct / 100, tone: toneOf(r.hot) }));
  const ram = bars.find(b => b.key === 'ram')!;
  return [...bars.filter(b => b !== ram), ram];
}
