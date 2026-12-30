// Ada bildirimlerinin sırası (design/secilen-dock-widget-ada.html bölüm 4, "Sırayla"). Saf fonksiyonlar: süre sayımı
// shell/notice.svelte.ts'de, çizim parts/NoticeStage.svelte'de.
//
// Kural: hiçbir bildirim yenisi geldi diye silinmez. Öndeki süresi kadar görünür, sonra sıradaki gelir; bekleyen sayısı
// kartın köşesinde yazar. Yanıt bekleyen onay sıraya girmez: hep önde durur ve cevaplanana kadar kapanmaz. Kalıcı
// olaylar (plan, Bitiş, bekleyen sonuç, araçta bekleyen onay) bir kez gösterilince "oturur": sıra boşalınca eskisi gibi
// çentikte kalır. Aynı kaynaktan çok bildirim birikirse fazlası son bekleyende birleşir ve sayısı yazılır.

import { noticeFor, type AgentEvent, type HeldResult, type Notice, type Reminder, type Toast } from './notice';
import type { TimerDone } from './store.svelte';
import type { ApprovalRequest, EventDue, ModeDone } from './types';

/** Bildirimin ekranda kalma süresi (eskizdeki HOLD) ve önemli olanlarınki (hata, plan, hatırlatma). */
export const HOLD_MS = 4600;
export const LONG_HOLD_MS = 8000;
/** Yarıda kesilen bildirim geri gelince en az bu kadar daha görünür. */
export const RESUME_MS = 1500;
/** Tuşa basınca çıkan anlık not (ses kapalı, pencere yok) bu sürede gösterilemezse düşer: geç gelen cevap yanıltır. */
export const INSTANT_STALE_MS = 10_000;
/** Aynı kaynaktan (oturum, uygulama) tek tek bekleyebilecek bildirim; fazlası sonuncuda birleşir. */
export const MAX_WAITING = 3;

export type Source =
  | { type: 'event'; due: EventDue }
  | { type: 'timer'; done: TimerDone }
  | { type: 'mode'; done: ModeDone & { key: number } }
  | { type: 'flash'; event: AgentEvent }
  | { type: 'held'; held: HeldResult }
  | { type: 'reminder'; reminder: Reminder }
  | { type: 'toast'; toast: Toast };

export interface Entry {
  /** Bildirimin anahtarı (noticeFor'un verdiği key ile aynı). */
  id: string;
  src: Source;
  /** Birleştirme kaynağı: oturum, uygulama ya da notun türü. */
  group: string;
  hold: number;
  /** Anlık not: sıradakilerin önüne geçer. */
  front: boolean;
  /** Gösterildikten sonra silinmez, çentikte kalır (plan, Bitiş, bekleyen sonuç). */
  sticky: boolean;
  /** Gösterimi bitti; yalnız kalıcılarda. */
  settled: boolean;
  /** Bu ana kadar gösterilemezse düşer (anlık notlar); null: hep bekler. */
  staleAt: number | null;
  /** Bu bildirimde birleşen diğerlerinin sayısı. */
  folded: number;
}

export type Incoming = Pick<Entry, 'id' | 'src'> & Partial<Omit<Entry, 'id' | 'src' | 'settled'>>;

export const isSticky = (src: Source): boolean => src.type === 'event' || src.type === 'mode' || src.type === 'held' || (src.type === 'timer' && !src.done.focus);

const groupOf = (src: Source, id: string): string =>
  src.type === 'flash' ? `session:${src.event.session}` : src.type === 'toast' ? `toast:${id.split(':')[0]}` : `${src.type}:${id}`;

/** Yeni bildirim sıraya girer. Aynı anahtar varsa yerinde yenilenir (su kartı gibi). `showing`: ekrandaki (birleştirilmez). */
export function enqueue(list: readonly Entry[], next: Incoming, showing: string | null = null): Entry[] {
  const at = list.findIndex(e => e.id === next.id);
  const entry: Entry = {
    group: groupOf(next.src, next.id),
    hold: HOLD_MS,
    front: false,
    sticky: isSticky(next.src),
    staleAt: null,
    folded: 0,
    ...next,
    settled: false,
  };
  if (at >= 0) return list.map((e, i) => (i === at ? entry : e));
  // Anlık notun eskisi (ör. sesi iki kez değiştirmek) artık yanlış bilgi: yerini yenisi alır.
  if (entry.front) return [...list.filter(e => !(e.front && e.group === entry.group)), entry];
  // Kalıcılar hiç birleşmez: her birinin kendi düğmeleri var.
  if (entry.sticky) return [...list, entry];
  const waiting = list.filter(e => e.group === entry.group && !e.settled && !e.sticky && e.id !== showing);
  const last = waiting.at(-1);
  if (waiting.length < MAX_WAITING || !last) return [...list, entry];
  // Yazı en yenisinin, yer sonuncunun: sıra uzamaz, kaç bildirim olduğu kaybolmaz.
  return list.map(e => (e === last ? { ...entry, folded: entry.folded + last.folded + 1 } : e));
}

/** Gösterimi bitti: kısa bildirim sıradan çıkar, kalıcı olan oturur. */
export function settleEntry(list: readonly Entry[], id: string): Entry[] {
  return list.flatMap(e => (e.id !== id ? [e] : e.sticky ? [{ ...e, settled: true }] : []));
}

/** Koşula uyanları çıkarır; hiçbiri uymazsa aynı liste döner (boş yere yeniden çizim olmasın). */
export function dropWhere(list: Entry[], gone: (e: Entry) => boolean): Entry[] {
  return list.some(gone) ? list.filter(e => !gone(e)) : list;
}

export const approvalKey = (r: ApprovalRequest, late: boolean) => (late ? `${r.id}:late` : r.id);

export type Top = { kind: 'approval'; request: ApprovalRequest } | { kind: 'entry'; entry: Entry };

export interface QueueInput {
  entries: readonly Entry[];
  approvals: readonly ApprovalRequest[];
  /** Kartı zaten gösterilmiş, artık adadan cevaplanamayan istekler. */
  seen: ReadonlySet<string>;
  /** Geç kalan istek yeniden hatırlatılır: anahtarı değişir (notice.ts noticeFor). */
  late: (r: ApprovalRequest) => boolean;
  now: number;
  /** Kullanıcının öne aldığı (listeden ya da küçültülmüş hapından): onayların da önüne geçer. */
  first?: string | null;
}

export const topId = (t: Top): string => (t.kind === 'entry' ? t.entry.id : t.request.id);

/** Şimdi gösterilecek olan ve arkasında bekleyenler. Hiçbiri yoksa top null (çentikte yalnız oturanlar kalır). */
export function lineUp({ entries, approvals, seen, late, now, first = null }: QueueInput): { top: Top | null; rest: Top[]; waiting: number } {
  const alive = entries.filter(e => !e.settled && (e.staleAt === null || e.staleAt > now));
  const line: Top[] = [
    ...approvals.filter(r => r.actionable),
    ...approvals.filter(r => !r.actionable && !seen.has(approvalKey(r, late(r)))),
  ].map(request => ({ kind: 'approval', request }) as const);
  for (const entry of [...alive.filter(e => e.front), ...alive.filter(e => !e.front)]) line.push({ kind: 'entry', entry });
  const at = first === null ? -1 : line.findIndex(t => topId(t) === first);
  if (at > 0) line.unshift(...line.splice(at, 1));
  // Birleşenler de beklemede sayılır: köşedeki sayı gerçek bildirim sayısıdır.
  const waiting = line.slice(1).reduce((n, t) => n + 1 + (t.kind === 'entry' ? t.entry.folded : 0), 0);
  return { top: line[0] ?? null, rest: line.slice(1), waiting };
}

export interface QueueRow {
  id: string;
  mood: Notice['mood'];
  who: string;
  text: string;
}

/** "+N sırada" listesinin satırı: kim ve ne. */
export function rowOf(t: Top, opts: { warm?: boolean; doneSummary?: boolean } = {}): QueueRow {
  if (t.kind === 'approval') {
    const r = t.request;
    const text = r.kind === 'question' ? r.questions[0]?.question || 'Soru soruyor' : r.kind === 'plan' ? 'Planını sundu' : r.detail || r.action;
    return { id: r.id, mood: 'attention', who: r.project, text };
  }
  const n = noticeOf(t.entry, opts);
  const base = { id: t.entry.id, mood: n.mood };
  if (n.ai) return { ...base, who: n.ai.project, text: n.ai.said || n.title };
  if (n.win) return { ...base, who: n.win.app, text: n.title || n.detail };
  return { ...base, who: n.title, text: n.detail };
}

/** Sıradaki bir girdinin yazısı (metinler notice.ts'te, tek yerde). */
export function noticeOf(e: Entry, opts: { warm?: boolean; doneSummary?: boolean } = {}): Notice {
  const src = e.src;
  const n =
    src.type === 'toast'
      ? { ...src.toast, more: 0 }
      : (noticeFor({
          approvals: [],
          ...opts,
          eventDue: src.type === 'event' ? src.due : null,
          timerDone: src.type === 'timer' ? src.done : null,
          modeDone: src.type === 'mode' ? src.done : null,
          flash: src.type === 'flash' ? src.event : null,
          held: src.type === 'held' ? [src.held] : [],
          reminder: src.type === 'reminder' ? src.reminder : null,
        }) as Notice);
  // Aynı saatte başka plan da varsa (Rust tek olayda sayısını verir) yazıda söylenir; köşedeki sayı sıranındır.
  const extra = [n.more > 0 ? `+${n.more} plan daha` : '', e.folded > 0 ? n.win?.msg ? `+${e.folded} mesaj daha` : `+${e.folded} bildirim daha` : ''].filter(Boolean);
  return { ...n, more: 0, detail: [n.detail, ...extra].filter(Boolean).join(' · ') };
}
