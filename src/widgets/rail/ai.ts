// AI geçişinin halkaları: her AI aracı hesabı ve Codex; dolu payı 5 saatlik limitten kalan. Saf, testli.
import { cardView } from '../../lib/limits';
import { liveAgent } from '../../lib/mood';
import type { AgentSession, PlanAccount } from '../../lib/types';
import { ordered, type RailPrefs, type RingView, type RowView } from './kinds';
import type { Cell } from './layout';

/** Rust `rings.rs` `AI` ile aynı. */
export const AI_RINGS = ['claude1', 'claude2', 'codex'] as const;
export type AiId = (typeof AI_RINGS)[number];
export type AiState = 'idle' | 'working' | 'waiting';

const COLORS: Record<AiId, string> = { claude1: '#f0977a', claude2: '#ef8fb6', codex: '#5b9cff' };
/** Bundan az kalınca halka kırmızı. */
const LOW = 10;
/** Tek satırlı hücre: yalnız yüzde. */
export const AI_CELL: Cell = { h: 76, top: 6, gap: 4 };

export interface AiInput {
  prefs: RailPrefs;
  agents: readonly AgentSession[];
  accounts: readonly PlanAccount[];
  now: number;
}

export const isCodex = (id: string): boolean => id === 'codex';
const slotOf = (id: AiId): 1 | 2 => (id === 'claude2' ? 2 : 1);

/** Bu halkanın oturumları. Hesabı bilinmeyen AI aracı oturumu (eski köprü) birinci hesabındır. */
function sessionsOf(id: AiId, { agents, now }: AiInput): AgentSession[] {
  const mine = isCodex(id) ? agents.filter(a => a.tool === 'codex') : agents.filter(a => a.tool === 'claude' && (a.account ?? 1) === slotOf(id));
  return mine.map(a => liveAgent(a, now));
}

const stateOf = (sessions: readonly AgentSession[]): AiState =>
  sessions.some(a => a.status === 'waiting_approval') ? 'waiting' : sessions.some(a => a.status === 'running') ? 'working' : 'idle';

/** Halkaya tıklanınca öne gelecek oturum; null: ada açılır. Onay ada kartından verilir, raydan verilmez. */
export function aiTarget(id: AiId, input: AiInput): string | null {
  const sessions = sessionsOf(id, input);
  if (stateOf(sessions) === 'waiting') return null;
  return sessions.filter(a => a.app).sort((a, b) => b.lastSeen - a.lastSeen)[0]?.id ?? null;
}

/** İkinci hesap var mı: adı ya da klasörü verilmiş, limiti okunmuş ya da oturumu görülmüş. */
export const second = ({ prefs, accounts, agents }: AiInput): boolean =>
  prefs.second || prefs.names[1] !== '' || accounts.some(a => a.slot === 2 && (a.at > 0 || a.label !== '')) || agents.some(a => a.tool === 'claude' && a.account === 2);

export interface AiRow extends RowView {
  state: AiState;
  /** Hesabın rengi (Zody'nin gövdesi); limit azalınca halka kızarır, bu değişmez. */
  tint: string;
  /** Dar yerdeki adı: hesabın adı ya da "Codex". */
  short: string;
}

export function aiRows(input: AiInput): AiRow[] {
  const { prefs, accounts, now } = input;
  const two = second(input);
  const name = (id: AiId) => {
    if (isCodex(id)) return 'Codex';
    const own = prefs.names[slotOf(id) - 1]!.trim();
    return own ? `Claude · ${own}` : two ? `Claude · ${slotOf(id)}. hesap` : 'Claude';
  };
  const short = (id: AiId) => (isCodex(id) ? 'Codex' : prefs.names[slotOf(id) - 1]!.trim() || (two ? `${slotOf(id)}. hesap` : 'Claude'));
  return ordered(prefs.ai, AI_RINGS)
    .filter(({ id }) => id !== 'claude2' || two)
    .map(({ id, on }) => {
      const sessions = sessionsOf(id, input);
      const state = stateOf(sessions);
      const account = isCodex(id) ? undefined : accounts.find(a => a.slot === slotOf(id));
      const limit = account && cardView(account, now);
      const [five, week] = [limit?.five ?? null, limit?.week ?? null];
      const renewed = (account?.fiveHour?.resetsAt ?? Infinity) <= now;
      const open = sessions.length ? `${sessions.length} oturum açık` : 'Açık oturum yok';
      const values: RingView['card']['values'] = [
        ...(five ? [{ text: `%${five.left}`, unit: '5 saat', low: five.left < LOW }] : []),
        ...(week ? [{ text: `%${week.left}`, unit: 'Hafta', low: week.left < LOW }] : []),
      ];
      if (!values.length) values.push({ text: '–', unit: isCodex(id) ? 'Limit bilgisi yok' : prefs.limits ? 'Limit okunamadı' : 'Limit kartları kapalı', low: false });
      const doing = state === 'waiting' ? 'onay bekliyor' : state === 'working' ? 'çalışıyor' : 'boşta';
      return {
        name: name(id),
        note: isCodex(id) || !prefs.limits ? 'Durum' : '5 saatlik ve haftalık limit',
        on,
        state,
        tint: COLORS[id],
        short: short(id),
        ring: {
          id,
          color: five && five.left < LOW ? 'var(--red)' : COLORS[id],
          label: `${name(id)}, ${doing}, ${five ? `kalan yüzde ${five.left}` : 'limit bilinmiyor'}`,
          fill: five && five.left / 100,
          top: five ? `%${five.left}` : '–',
          card: {
            title: state === 'waiting' ? 'Onay bekliyor' : name(id),
            wait: state === 'waiting',
            values,
            foot: state === 'waiting' ? name(id) : limit?.state === 'stale' ? `Son bilinen, ${limit.ago}` : !five ? open : renewed ? 'Limit yenilendi' : five.reset,
          },
        },
      };
    });
}
