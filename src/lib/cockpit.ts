// Kokpit ana ekranının saf hesapları (K2; design/kokpit-karsilama.html §3–4, tema-kokpit.html "Kapalı hap").
// Selam satırı, günün sayıları, oturum kartları, haptaki oturum noktaları ve "sen yokken biten" sayısı.
// Biten işlerin kaydı (K4'ten beri Gelenler'in kaynağı: biten, hata, verilen onay; kısa özetle) yalnız bellekte
// durur, en çok MAX_DONE kayıt; diske ve log'a yazılmaz.

import { byUrgency } from './agent-view';
import { readable } from './approval';
import { since } from './format';
import { greetWord } from './peek';
import type { AgentSession, AgentStatus, ApprovalRequest } from './types';

/** Gelenler kaydının türü (K4): biten tur, hata, verilen onay. */
export type InboxKind = 'done' | 'error' | 'approval';

/** Bir tur bitti, durdu ya da bir onay verildi. Kısa özet; yalnız bellekte. */
export interface DoneEntry {
  key: string;
  at: number;
  kind: InboxKind;
  /** Oturum kimliği ("Aç" o oturumun AI ayrıntısını açar); bilinmiyorsa boş. */
  session: string;
  /** "blog · AI aracı". */
  name: string;
  /** Ajanın son sözünün başı, hata adımı ya da onaylanan komut. */
  text: string;
  /** "4 dosya +120 −32"; yoksa boş. */
  files: string;
  /** Turun süresi (ms); bilinmiyorsa null. */
  took: number | null;
}

/** Bellekteki kayıt en çok bu kadar iş tutar. */
export const MAX_DONE = 200;

const dayOf = (t: number) => new Date(t).toDateString();

/** Turun anahtarı: aynı tur iki kez sayılmasın. */
export const doneKey = (a: Pick<AgentSession, 'id' | 'turnEndedAt' | 'statusSince'>) => `${a.id}:${a.turnEndedAt ?? a.statusSince}`;

const TOOL: Record<AgentSession['tool'], string> = { claude: 'Claude', codex: 'Codex' };
export const sessionName = (a: Pick<AgentSession, 'project' | 'tool'>) => `${a.project} · ${TOOL[a.tool] ?? a.tool}`;

function inboxEntry(a: AgentSession): DoneEntry | null {
  const base = { session: a.id, name: sessionName(a), files: fileNote(a) };
  if (a.status === 'done') {
    const at = a.turnEndedAt ?? a.statusSince;
    const took = a.turnStartedAt != null && a.turnStartedAt < at ? at - a.turnStartedAt : null;
    return { ...base, key: doneKey(a), at, kind: 'done', text: firstWords(a.lastReply, 160) || a.step, took };
  }
  if (a.status === 'error') {
    return { ...base, key: `${a.id}:err:${a.statusSince}`, at: a.statusSince, kind: 'error', text: a.step || firstWords(a.lastReply, 160), took: null };
  }
  return null;
}

/** Yeni biten ya da hataya düşen turları kayda ekler (yalnız bugün olanları; kayıt en çok MAX_DONE tutar).
 *  Değişiklik yoksa aynı diziyi döndürür. */
export function recordDone(log: readonly DoneEntry[], agents: readonly AgentSession[], now = Date.now()): readonly DoneEntry[] {
  const today = dayOf(now);
  const known = new Set(log.map(e => e.key));
  const fresh = agents.map(inboxEntry).filter((e): e is DoneEntry => e !== null && !known.has(e.key) && dayOf(e.at) === today);
  if (!fresh.length) return log;
  return [...log, ...fresh].slice(-MAX_DONE);
}

/** Verilen onayı kayda düşürür (izin, ret, hep izin ya da plan için "yeniden düşün"). */
export function recordApproval(
  log: readonly DoneEntry[],
  request: Pick<ApprovalRequest, 'id' | 'action' | 'detail' | 'kind'>,
  session: Pick<AgentSession, 'id' | 'project' | 'tool'> | null,
  decision: 'allow' | 'deny' | 'always' | 'revise',
  now = Date.now(),
): readonly DoneEntry[] {
  const key = `approval:${request.id}`;
  if (log.some(e => e.key === key)) return log;
  const what = request.kind === 'plan' ? 'Plan' : request.kind === 'question' ? 'Soru' : request.action || 'İstek';
  const verb = decision === 'deny' ? 'reddettin' : decision === 'revise' ? 'yeniden düşünmesini istedin' : decision === 'always' ? 'hep izin verdin' : 'izin verdin';
  const detail = request.kind === 'permission' && request.detail ? `: ${request.detail}` : '';
  const entry: DoneEntry = {
    key,
    at: now,
    kind: 'approval',
    session: session?.id ?? '',
    name: session ? sessionName(session) : 'Onay',
    text: `${what}${detail} · sen ${verb}`,
    files: '',
    took: null,
  };
  return [...log, entry].slice(-MAX_DONE);
}

/** Bağlam'daki sık kullanılan istemler (K4); çember menüde de var (Rust cember/live.rs `PROMPT_LIST`, aynı kalmalı).
 *  Seçilen Kokpit'in yazma kutusuna düşer. Kendi istemlerini
 *  eklemek K5'te (ayar olarak saklanması gerekir). */
export const PROMPTS: readonly { text: string; note: string }[] = [
  { text: 'Testleri çalıştır, kırılanı düzelt', note: 'Seçili ajana' },
  { text: 'Bu hatayı açıkla ve çöz', note: 'Raftaki dosyalarla birlikte gönder' },
  { text: 'Değişiklikleri özetle, commit mesajı yaz', note: 'Seçili ajana' },
  { text: 'Kaldığın yerden devam et', note: 'Seçili ajana' },
];

export type InboxFilter = 'all' | InboxKind;

/** Gelenler listesi: en yeni üstte, filtreye göre. */
export function inboxOf(log: readonly DoneEntry[], filter: InboxFilter = 'all'): DoneEntry[] {
  return log.filter(e => filter === 'all' || e.kind === filter).reverse();
}

/** Satırın başlığı: "blog · AI aracı bitirdi", "api · AI aracı durdu", "zodyvels · onay verildi". */
export function inboxTitle(e: Pick<DoneEntry, 'kind' | 'name'>): string {
  if (e.kind === 'approval') return `${e.name.split(' · ')[0]} · onay`;
  return `${e.name} ${e.kind === 'done' ? 'bitirdi' : 'durdu'}`;
}

/** "3 dk önce · 18 dk sürdü". */
export function inboxWhen(e: Pick<DoneEntry, 'at' | 'took'>, now = Date.now()): string {
  const ago = since(e.at, now);
  const when = ago === 'şimdi' ? 'şimdi' : `${ago} önce`;
  return e.took != null && e.took >= 60_000 ? `${when} · ${since(now - e.took, now)} sürdü` : when;
}

export interface DayCounts {
  done: number;
  waiting: number;
  running: number;
}

/** Selam satırının sayıları: bugün biten, onay bekleyen, çalışan. */
export function dayCounts(log: readonly DoneEntry[], agents: readonly Pick<AgentSession, 'status'>[], approvals: number, now = Date.now()): DayCounts {
  const today = dayOf(now);
  return {
    done: log.filter(e => e.kind === 'done' && dayOf(e.at) === today).length,
    waiting: Math.max(approvals, agents.filter(a => a.status === 'waiting_approval').length),
    running: agents.filter(a => a.status === 'running').length,
  };
}

/** Gün › Bugün'deki tek satırlık AI özeti (G6): sıfır olan parça yazılmaz, hepsi sıfırsa boş. */
export function daySummary(c: DayCounts): string {
  const parts = [c.done ? `${c.done} bitti` : '', c.waiting ? `${c.waiting} bekliyor` : '', c.running ? `${c.running} çalışıyor` : ''].filter(Boolean);
  return parts.length ? `Bugün ${parts.join(' · ')}` : '';
}

/** Günlük selamda gösterilen en çok Gelenler satırı. */
export const DIGEST_ROWS = 3;

export interface DailyDigest {
  /** Bugün hataya düşen tur sayısı. */
  errors: number;
  /** Bugünkü Gelenler, en yeni üstte, en çok DIGEST_ROWS. */
  recent: DoneEntry[];
  /** Gösterilmeyen bugünkü kayıt sayısı ("Gelenler'de 4 tane daha"). */
  more: number;
}

/** Kokpit'in her gün selamı (K5): bugünün Gelenler özeti. Kaynak yalnız bellekteki kayıt. */
export function dailyDigest(log: readonly DoneEntry[], now = Date.now()): DailyDigest {
  const today = dayOf(now);
  const list = inboxOf(log).filter(e => dayOf(e.at) === today);
  return {
    errors: list.filter(e => e.kind === 'error').length,
    recent: list.slice(0, DIGEST_ROWS),
    more: Math.max(0, list.length - DIGEST_ROWS),
  };
}

/** Gelenler'de okunmamış (K4): ada kapalıyken gelen ve "Tamam" denmemiş kayıtlar. Haptaki rozet ve üst
 *  çubuktaki "Gelenler N" aynı sayı. Verilen onaylar sayılmaz (onları sen verdin). */
export function awayCount(log: readonly Pick<DoneEntry, 'key' | 'at' | 'kind'>[], seenAt: number, read: ReadonlySet<string> = new Set()): number {
  return log.filter(e => e.kind !== 'approval' && e.at > seenAt && !read.has(e.key)).length;
}

/** "İyi akşamlar" ya da yalnız "İyi akşamlar". */
export function greeting(hour: number, name: string): string {
  const n = name.trim();
  return n ? `${greetWord(hour)}, ${n}` : greetWord(hour);
}

/** Selamın yanındaki kısa not: "· 3 ajan seninle". */
export function companyNote(count: number): string {
  if (count === 0) return '';
  return count === 1 ? 'bir ajan seninle' : `${count} ajan seninle`;
}

/** Durumun noktası (CSS değişkeni): turuncu çalışıyor, sarı onay, yeşil bitti, kırmızı hata, gri boşta. */
export const DOT: Record<AgentStatus, string> = {
  running: 'var(--st-working)',
  waiting_approval: 'var(--st-approval)',
  done: 'var(--st-done)',
  error: 'var(--st-error)',
  waiting_input: 'var(--text-3)',
};

/** Haptaki oturum noktaları en çok bu kadar. */
export const MAX_DOTS = 5;

/** Kapalı hapın oturum noktaları, en acil solda. Tek oturum varken nokta yok (hap bugünkü gibi davranır). Sekmeler
 *  temasının AI sekmesi tek oturumu da gösterir (`from` 1) ve en çok `max` nokta taşır. */
export function sessionDots(agents: readonly Pick<AgentSession, 'status' | 'lastSeen'>[], from = 2, max = MAX_DOTS): string[] {
  if (agents.length < from) return [];
  return byUrgency([...agents])
    .slice(0, max)
    .map(a => DOT[a.status]);
}

export type CardAction = 'allow' | 'open' | 'ok';

export interface SessionCard {
  id: string;
  /** "zodyvels · AI aracı". */
  name: string;
  /** "Çalışıyor · 12 dk". */
  status: string;
  /** Ne yapıyor ya da ajanın son sözü. */
  text: string;
  /** Kod parçası (onay komutu); varsa metnin sonunda tek satır. */
  code: string | null;
  /** Değişen dosyalar: "5 dosya +184 −41"; yoksa boş. */
  files: string;
  tone: string;
  /** Kartın tek düğmesi: onayda İzin ver, bitende Tamam, diğerlerinde Aç. */
  action: CardAction;
  /** İzin verilecek istek (yalnız action 'allow'). */
  approvalId: string | null;
}

/** Ajanın son sözünün ilk cümlesi, Markdown işaretleri atılmış; en çok `max` karakter. */
export function firstWords(reply: string | null, max = 110): string {
  if (!reply) return '';
  const plain = reply
    .replace(/```[\s\S]*?```/g, ' ')
    .replace(/^\s*(?:[-*+]|\d+\.)\s+/gm, '')
    .replace(/[`*_#>]|\[([^\]]*)\]\([^)]*\)/g, (_, link?: string) => link ?? '')
    .replace(/\s+/g, ' ')
    .trim();
  return plain.length > max ? `${plain.slice(0, max - 1).trimEnd()}…` : plain;
}

function fileNote(a: Pick<AgentSession, 'changed'>): string {
  if (!a.changed.length) return '';
  let plus = 0;
  let minus = 0;
  for (const f of a.changed) {
    plus += f.added;
    minus += f.removed;
  }
  const lines = plus || minus ? ` +${plus} −${minus}` : '';
  return `${a.changed.length} dosya${lines}`;
}

/** Kokpit kartındaki tek satıra sığan en uzun komut; uzununda kart "İzin ver" yerine "Aç" gösterir. */
export const CARD_CODE = 34;

/** Oturumun kartı. Onay isteği varsa kart onu söyler. */
export function cardOf(
  a: AgentSession,
  approval: (Pick<ApprovalRequest, 'id' | 'kind' | 'action' | 'detail' | 'actionable'> & Partial<Pick<ApprovalRequest, 'full' | 'clipped' | 'files' | 'risks'>>) | null,
  now = Date.now(),
): SessionCard {
  const name = sessionName(a);
  const base = { id: a.id, name, files: fileNote(a), tone: DOT[a.status], code: null as string | null, approvalId: null as string | null };
  if (a.status === 'waiting_approval' && !approval) {
    // Karar araçta (adada istek yok): yalnız ne beklediğini söyler, ayrıntıyı açar.
    return { ...base, status: `Onay bekliyor · ${since(a.statusSince, now)}`, text: a.step || 'Onayını bekliyor', action: 'open' };
  }
  if (approval) {
    const permission = approval.kind === 'permission' && approval.actionable && readable(approval) && approval.detail.length <= CARD_CODE;
    const what = approval.kind === 'question' ? 'Soru soruyor' : approval.kind === 'plan' ? 'Planını onaylaman bekleniyor' : 'Komut çalıştırmak istiyor';
    return {
      ...base,
      tone: DOT.waiting_approval,
      status: `Onay bekliyor · ${since(a.statusSince, now)}`,
      text: `${what}:`,
      code: approval.detail || approval.action || null,
      action: permission ? 'allow' : 'open',
      approvalId: permission ? approval.id : null,
    };
  }
  const said = firstWords(a.lastReply);
  switch (a.status) {
    case 'running':
      return { ...base, status: `Çalışıyor · ${since(a.turnStartedAt ?? a.statusSince, now)}`, text: a.step || said, action: 'open' };
    case 'done':
      return { ...base, status: `Bitti · ${since(a.statusSince, now)} önce`.replace('şimdi önce', 'şimdi'), text: said ? `"${said}"` : a.step, action: 'ok' };
    case 'error':
      return { ...base, status: 'Hata', text: a.step || said, action: 'open' };
    default:
      return { ...base, status: `Boşta · ${since(a.statusSince, now)}`, text: said ? `Son: "${said}"` : a.step, action: 'open' };
  }
}

/** Kartlar en acil solda; bitmiş ve "Tamam" denmiş oturumlar listede yok. */
export function cardsOf(agents: readonly AgentSession[], approvals: readonly ApprovalRequest[], dismissed: ReadonlySet<string>, now = Date.now()): SessionCard[] {
  return byUrgency(agents.filter(a => !(a.status === 'done' && dismissed.has(doneKey(a))))).map(a =>
    cardOf(a, approvals.find(r => r.sessionId === a.id) ?? null, now),
  );
}

/**
 * Kokpit göz atma ekranı (karsilama-liste-devir §2, design/karsilama-calisma-alani.html sahne 3): solda en çok
 * `lanes` oturum şeridi (cardsOf sırası, en acil üstte), sığmayanlar "+N"; ortada odaktaki iş. Odak, şeritlerden
 * seçilen oturumdur (`selected`, yalnız bellekte); seçim yoksa ya da o oturum artık şeritte değilse en acil kart.
 */
export interface CockpitPeek {
  lanes: SessionCard[];
  more: number;
  focus: SessionCard | null;
}

export function peekOf(cards: readonly SessionCard[], selected: string | null, lanes = 3): CockpitPeek {
  const shown = cards.slice(0, lanes);
  const focus = shown.find(c => c.id === selected) ?? shown[0] ?? null;
  return { lanes: shown, more: Math.max(0, cards.length - shown.length), focus };
}

/** "dünden kalan" kaydının zaman notu: "bugün 21:05", "dün 22:10", "3 gün önce". */
export function recallWhen(at: number, now: number): string {
  const day = (t: number) => new Date(new Date(t).toDateString()).getTime();
  const days = Math.round((day(now) - day(at)) / 86_400_000);
  const time = new Date(at).toLocaleTimeString('tr-TR', { hour: '2-digit', minute: '2-digit' });
  if (days <= 0) return `bugün ${time}`;
  if (days === 1) return `dün ${time}`;
  return `${days} gün önce`;
}

/** "Çalışıyor · 12 dk" → ["Çalışıyor", "12 dk"]. */
export function statusParts(status: string): [string, string] {
  const i = status.indexOf(' · ');
  return i < 0 ? [status, ''] : [status.slice(0, i), status.slice(i + 3)];
}
