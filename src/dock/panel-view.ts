// Karo panellerinin içerik kararları. Saf, testli (tests/dock-panel.test.ts). Olmayan veri null ya da boş liste döner:
// panel o satırı hiç çizmez.
import { addDays, isoDay, plansOn } from '../lib/agenda';
import { byUrgency } from '../lib/agent-view';
import { since } from '../lib/format';
import { leftLabel } from '../lib/limits';
import { liveAgent } from '../lib/mood';
import type { AgentSession, AgentStatus, CalEvent, NowPlaying } from '../lib/types';
import { calendarWidget } from '../widgets/model';
import { calendarTile } from './tile-view';
import { dockZody, type DockZody } from './zody';

/** Rust `nameless::Row`: oturumun adı, projesi ve kimliği yoktur; `key` yalnız "Oturuma git" içindir. */
export interface AiRow {
  key: number;
  no: number;
  status: AgentStatus;
  statusSince: number;
  lastSeen: number;
  holding: boolean;
  busy: boolean;
}
export interface AiLine {
  key: number;
  no: number;
  tone: 'wait' | 'bad' | 'work' | 'done';
  text: string;
  ago: string;
  /** Kullanıcıyı bekliyor: düğmesi öne çıkar. */
  asks: boolean;
}
/** Panelde en çok bu kadar oturum satırı; fazlası sayıyla söylenir. */
export const AI_LINES = 4;

const STATUS: Record<AgentStatus, [AiLine['tone'], string]> = {
  waiting_approval: ['wait', 'Onay bekliyor'],
  waiting_input: ['wait', 'Cevap bekliyor'],
  running: ['work', 'Çalışıyor'],
  error: ['bad', 'Hata verdi'],
  done: ['done', 'Bitti'],
};
/** Zody panelinin özeti ve satırları; sessiz kalan "çalışıyor" adayla aynı kuralla düzelir (mood.ts `liveAgent`). */
export function aiPanel(rows: readonly AiRow[], now: number): { zody: DockZody; lines: AiLine[]; more: number } {
  const live = byUrgency(rows.map(r => {
    const seen = { status: r.status, statusSince: r.statusSince, lastSeen: r.lastSeen, holding: r.holding, steps: r.busy ? [{ state: 'now' }] : [] };
    const { status, statusSince } = liveAgent(seen as unknown as AgentSession, now);
    return { ...r, status, statusSince };
  }));
  const lines = live.slice(0, AI_LINES).map(r => ({ key: r.key, no: r.no, tone: STATUS[r.status][0], text: STATUS[r.status][1], ago: since(r.statusSince, now), asks: r.status === 'waiting_approval' || r.status === 'waiting_input' }));
  return { zody: dockZody(live, live.filter(r => r.status === 'waiting_approval').length, false), lines, more: live.length - lines.length };
}

export interface PlanLine {
  id: number;
  time: string;
  title: string;
  length: string;
}
export interface AgendaPanel {
  day: number;
  weekday: string;
  /** "Aralık 2026" */
  month: string;
  /** Sıradaki ya da süren plan; yakında plan yoksa null. */
  lead: { title: string; when: string } | null;
  later: PlanLine[];
  tomorrow: PlanLine[];
}
const line = (e: CalEvent): PlanLine => ({ id: e.id, time: e.time ?? 'Gün boyu', title: e.title, length: e.time && e.minutes ? leftLabel(e.minutes * 60_000) : '' });
export function agendaPanel(now: number, events: readonly CalEvent[]): AgendaPanel {
  const list = [...events];
  const w = calendarWidget(now, list);
  const tile = calendarTile(now, list);
  const first = w.plans.find(p => p.time.includes(':')) ?? w.plans[0];
  const d = new Date(now);
  // Bugün boşsa yarının ilk planı zaten üstte yazar, altta yinelenmez.
  const tomorrow = plansOn(list, addDays(isoDay(d), 1)).filter(e => first || e.id !== w.soon?.id);
  return {
    day: w.day,
    weekday: w.weekday,
    month: `${w.month} ${d.getFullYear()}`,
    lead: first || w.soon ? { title: tile.a, when: tile.b } : null,
    later: w.plans.filter(p => p !== first).slice(0, 3).map(({ id, time, title, length }) => ({ id, time, title, length })),
    tomorrow: tomorrow.slice(0, 2).map(line),
  };
}

/** Çalan parçanın şu anki konumu (ms); konum yalnız yayında gelir, çalarken buradan ileri sayılır. */
export function trackAt(m: Pick<NowPlaying, 'playing' | 'positionMs' | 'durationMs' | 'updatedAt'>, now: number): number {
  return Math.min(m.durationMs, Math.max(0, m.positionMs + (m.playing ? Math.max(0, now - m.updatedAt) : 0)));
}
/** "4:05", bir saatten uzunsa "1:04:05". */
export function trackTime(ms: number): string {
  const s = Math.max(0, Math.floor(ms / 1000));
  const two = (n: number) => String(n).padStart(2, '0');
  const h = Math.floor(s / 3600);
  return h ? `${h}:${two(Math.floor(s / 60) % 60)}:${two(s % 60)}` : `${Math.floor(s / 60)}:${two(s % 60)}`;
}
