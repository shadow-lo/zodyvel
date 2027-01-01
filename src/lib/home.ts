// Sekmeler › Karşılama Ekranı (18.12.2026 kartlar, 19.12.2026 modüler): selamın altında tek geniş şeritte, ince
// çizgilerle ayrılmış en çok 4 parça. Kullanıcı parçaları ve sırayı seçer; Günlük ve İş diye iki hazır dizilişi vardır
// (`appearance.home`). Kapalı modülün parçası hiç çizilmez, verisi okunmaz. Saf; zamanlayıcı yok.
import { addDays, dayDiff, isoDay, nextPlan, plansOn } from './agenda';
import { since } from './format';
import { cardView, type WindowView } from './limits';
import { money, tokens, type UsageTotals } from './usage';
import { todoListOn, type AgentSession, type AgentStatus, type CalEvent, type HomePiece, type HomePrefs, type HomePreset, type PlanAccount, type Settings, type Todo } from './types';

/** Şeritte en çok bu kadar parça. */
export const HOME_MAX = 4;
/** Karşılama ekranının boyu (çubuk boşluğu ve sabitlenenler hariç; levels.ts ekler). */
export const HOME_SIZE = { w: 720, h: 258 } as const;

export interface PieceInfo {
  id: HomePiece;
  title: string;
  /** Şeritteki genişlik payı (grid fr). */
  weight: number;
  /** Kapalıyken söylenecek modül adı (lib/modules.ts'deki adıyla). */
  module: string;
}

export const HOME_PIECES: readonly PieceInfo[] = [
  { id: 'music', title: 'Müzik', weight: 1.4, module: 'Müzik ve kontroller' },
  { id: 'day', title: 'Takvim', weight: 1.4, module: 'Ajanda' },
  { id: 'weather', title: 'Hava', weight: 0.8, module: 'Hava durumu' },
  { id: 'water', title: 'Su', weight: 1, module: 'Su ve mola' },
  { id: 'ai', title: 'AI', weight: 1.15, module: 'AI Yöneticisi' },
  { id: 'limit', title: 'Limit', weight: 0.95, module: 'Kullanım ve limit' },
];

export const HOME_PRESETS: readonly { id: HomePreset; title: string }[] = [
  { id: 'daily', title: 'Günlük' },
  { id: 'work', title: 'İş' },
];

/** Varsayılan diziliş; Rust settings.rs `HomePrefs::default` ile aynı. */
export const homeDefaults = (): HomePrefs => ({ preset: 'daily', daily: ['music', 'day', 'weather', 'water'], work: ['ai', 'day', 'limit', 'music'] });

export const pieceInfo = (id: HomePiece): PieceInfo => HOME_PIECES.find(p => p.id === id)!;

/** Bilinmeyen ve yinelenen parçalar atılır, en çok HOME_MAX. */
export function cleanPieces(list: readonly string[]): HomePiece[] {
  const known = [...new Set(list)].filter((id): id is HomePiece => HOME_PIECES.some(p => p.id === id));
  return known.slice(0, HOME_MAX);
}

/** Parçanın modülü açık mı. Takvim, Ajanda ya da Yapılacaklar'dan biri açıksa; Limit, limit kartları ya da kullanım özeti açıksa. */
export function pieceOn(s: Pick<Settings, 'modules' | 'features'>, id: HomePiece): boolean {
  const { modules: m, features: f } = s;
  switch (id) {
    case 'music':
      return m.music;
    case 'day':
      return m.agenda || todoListOn(m);
    case 'weather':
      return f.widgetWeather;
    case 'water':
      return f.water;
    case 'ai':
      return m.agents;
    case 'limit':
      return f.planLimit || f.usage;
  }
}

/** Parçayı ekler ya da çıkarır; yer yoksa liste değişmez. */
export function togglePiece(list: readonly HomePiece[], id: HomePiece): HomePiece[] {
  if (list.includes(id)) return list.filter(p => p !== id);
  return list.length >= HOME_MAX ? [...list] : [...list, id];
}

/** Parçayı bir yer sola (-1) ya da sağa (1) taşır. */
export function movePiece(list: readonly HomePiece[], id: HomePiece, by: -1 | 1): HomePiece[] {
  const out = [...list];
  const from = out.indexOf(id);
  const to = from + by;
  if (from < 0 || to < 0 || to >= out.length) return out;
  [out[from], out[to]] = [out[to]!, out[from]!];
  return out;
}

export interface WeekDay {
  iso: string;
  /** Ayın günü. */
  day: number;
  /** "Pt", "Sa"... */
  name: string;
  today: boolean;
  past: boolean;
  /** O gün plan var. */
  busy: boolean;
}

export const WEEK = ['Pt', 'Sa', 'Ça', 'Pe', 'Cu', 'Ct', 'Pz'] as const;

/** Bu hafta, pazartesiden pazara. `events` null: Ajanda kapalı, nokta yok. */
export function weekStrip(now: Date, events: CalEvent[] | null): WeekDay[] {
  const today = isoDay(now);
  const monday = addDays(today, -((now.getDay() + 6) % 7));
  return WEEK.map((name, i) => {
    const iso = addDays(monday, i);
    return { iso, day: Number(iso.slice(8)), name, today: iso === today, past: dayDiff(iso, today) < 0, busy: events ? plansOn(events, iso).length > 0 : false };
  });
}

/** Su kabarcığının doluluğu (0–1); hedef aşılınca dolu kalır. */
export function waterFill(glasses: number, goal: number): number {
  return goal > 0 ? Math.min(1, Math.max(0, glasses / goal)) : 0;
}

export type HomeTone = 'plan' | 'todo' | 'work' | 'wait' | 'done' | 'error' | 'idle';

export type HomeCard =
  | { kind: 'next'; tone: 'plan' | 'todo'; title: string; sub: string; foot: string; go: 'agenda' | 'todos' }
  | { kind: 'ai'; tone: HomeTone; title: string; sub: string; counts: { work: number; wait: number; done: number; error: number }; session: string | null }
  | { kind: 'limit'; left: number; tone: WindowView['tone']; sub: string; bars: { left: number; tone: WindowView['tone'] }[] }
  | { kind: 'spend'; cost: string; sub: string };

export interface NextInput {
  now: number;
  /** Ajanda modülü kapalıysa null. */
  events: CalEvent[] | null;
  /** Yapılacaklar modülü kapalıysa null. */
  todos: readonly Todo[] | null;
}

const pad = (n: number) => String(n).padStart(2, '0');

/** "48 dk sonra", "2 sa sonra", "şimdi". */
export function inLabel(ms: number): string {
  const m = Math.round(ms / 60_000);
  if (m <= 0) return 'şimdi';
  if (m < 60) return `${m} dk sonra`;
  const h = Math.floor(m / 60);
  const r = m % 60;
  return r && h < 3 ? `${h} sa ${r} dk sonra` : `${h} sa sonra`;
}

/** Sıradaki: bugünün saatli sıradaki planı (gün içinde), yoksa ilk açık yapılacak. */
export function nextCard(i: NextInput): Extract<HomeCard, { kind: 'next' }> | null {
  if (i.events?.length) {
    const now = new Date(i.now);
    const next = nextPlan(i.events, now, { horizon: 0, allDay: false, running: true });
    if (next && next.date === isoDay(now) && next.start !== null) {
      const at = new Date(now.getFullYear(), now.getMonth(), now.getDate(), 0, next.start).getTime();
      const time = `${pad(Math.floor(next.start / 60))}:${pad(next.start % 60)}`;
      return { kind: 'next', tone: 'plan', title: next.event.title, sub: 'Ajanda', foot: at <= i.now ? `${time} · sürüyor` : `${time} · ${inLabel(at - i.now)}`, go: 'agenda' };
    }
  }
  const open = i.todos?.filter(t => !t.done) ?? [];
  if (open[0]) {
    const sub = open[0].tag ? `#${open[0].tag}` : 'Yapılacaklar';
    return { kind: 'next', tone: 'todo', title: open[0].text, sub, foot: open.length > 1 ? `${open.length} açık iş` : 'Tek iş kaldı', go: 'todos' };
  }
  return null;
}

const RANK: Record<AgentStatus, number> = { waiting_approval: 0, waiting_input: 1, running: 2, error: 3, done: 4 };
const TONE: Record<AgentStatus, HomeTone> = { waiting_approval: 'wait', waiting_input: 'wait', running: 'work', error: 'error', done: 'done' };

/** AI: öne çıkan oturum (bekleyen önce, sonra çalışan) ve durum sayıları. Oturum yoksa sakin kart. */
export function aiCard(agents: readonly AgentSession[], now: number): Extract<HomeCard, { kind: 'ai' }> {
  const counts = { work: 0, wait: 0, done: 0, error: 0 };
  for (const a of agents) {
    if (a.status === 'running') counts.work++;
    else if (a.status === 'waiting_approval' || a.status === 'waiting_input') counts.wait++;
    else if (a.status === 'done') counts.done++;
    else if (a.status === 'error') counts.error++;
  }
  const lead = [...agents].sort((a, b) => RANK[a.status] - RANK[b.status] || b.statusSince - a.statusSince)[0];
  if (!lead) return { kind: 'ai', tone: 'idle', title: 'Oturum yok', sub: 'Claude başlayınca burada', counts, session: null };
  const sub =
    lead.status === 'waiting_approval'
      ? 'Onayını bekliyor'
      : lead.status === 'waiting_input'
        ? 'Cevabını bekliyor'
        : lead.status === 'running'
          ? lead.step || 'Çalışıyor'
          : lead.status === 'error'
            ? `${lead.step || 'Hata verdi'} · ${since(lead.statusSince, now)}`
            : `Bitti · ${since(lead.statusSince, now)}`;
  return { kind: 'ai', tone: TONE[lead.status], title: lead.project, sub, counts, session: lead.id };
}

/** Kalan limit: hesapların en darda olan penceresi büyük yazılır; her canlı hesap için ince bir çubuk. */
export function limitCard(accounts: readonly PlanAccount[], now: number): Extract<HomeCard, { kind: 'limit' }> | null {
  const views = accounts.map(a => cardView(a, now)).filter(c => c.state !== 'empty');
  const bars: { left: number; tone: WindowView['tone']; reset: string }[] = [];
  for (const c of views) {
    const w = [c.five, c.week].filter((x): x is WindowView => x !== null).sort((a, b) => a.left - b.left)[0];
    if (w) bars.push({ left: w.left, tone: w.tone, reset: c.state === 'stale' ? `son bilinen · ${c.ago}` : w.reset });
  }
  if (!bars.length) return null;
  const low = [...bars].sort((a, b) => a.left - b.left)[0]!;
  return { kind: 'limit', left: low.left, tone: low.tone, sub: low.reset, bars: bars.map(({ left, tone }) => ({ left, tone })) };
}

/** Bugün AI harcaması (yerel kayıtlardan tahmini API maliyeti). Hiç kullanım yoksa kart yok. */
export function spendCard(today: UsageTotals): Extract<HomeCard, { kind: 'spend' }> | null {
  if (today.tokens <= 0 && today.cost <= 0) return null;
  return { kind: 'spend', cost: money(today.cost), sub: `${tokens(today.tokens)} token · ${today.sessions} oturum` };
}
