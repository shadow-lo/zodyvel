// Kokpit'in bellekteki durumu (K2, K4): biten/duran turların ve verilen onayların kaydı (Gelenler), adanın en son
// açık görüldüğü an, "Tamam" denen bitmiş kartlar ve Gelenler'de okundu sayılanlar. Hiçbiri diske ya da log'a
// yazılmaz ("dünden kalan" için küçük bir özet ayrıca recall.svelte.ts ile diske gider); Zodyvel kapanınca düşer. Kayıt Island.svelte'deki bir etkiyle, yalnız oturum listesi değişince
// güncellenir (zamanlayıcı yok). Yalnız Kokpit teması ve AI modülü açıkken doldurulur.

import { awayCount, recordApproval, recordDone, type DoneEntry } from './cockpit';
import type { AgentSession, ApprovalRequest } from './types';

export const cockpit = $state({
  log: [] as readonly DoneEntry[],
  /** Gelenler en son açıkken geçen an; bundan sonra gelenler okunmamış sayılır (K4; K2–K3'te ada açılınca da
   *  sıfırlanıyordu, artık yalnız Gelenler sayfası sıfırlar). */
  seenAt: Date.now(),
  /** "Tamam" denen bitmiş turların anahtarları (doneKey). */
  dismissed: [] as string[],
  /** Gelenler'de "Tamam" denen kayıtlar (okundu). */
  read: [] as string[],
  /** Bağlam'da seçilen istem: Kokpit açılınca yazma kutusuna düşer (bir kez). */
  draft: '',
});

/** Yeni biten/hataya düşen turları kayda ekler; eklenenleri döndürür ("dünden kalan" kaydı için). */
export function trackDone(agents: readonly AgentSession[], now = Date.now()): DoneEntry[] {
  const next = recordDone(cockpit.log, agents, now);
  if (next === cockpit.log) return [];
  const known = new Set(cockpit.log.map(e => e.key));
  cockpit.log = next;
  return next.filter(e => !known.has(e.key) && (e.kind === 'done' || e.kind === 'error'));
}

/** Verilen onay Gelenler'e iz bırakır (store.svelte.ts answerApproval, yalnız Kokpit'te çağırır). */
export function trackApproval(
  request: Pick<ApprovalRequest, 'id' | 'action' | 'detail' | 'kind'>,
  session: Pick<AgentSession, 'id' | 'project' | 'tool'> | null,
  decision: 'allow' | 'deny' | 'always' | 'revise',
): void {
  const next = recordApproval(cockpit.log, request, session, decision);
  if (next !== cockpit.log) cockpit.log = next;
}

/** Bağlam → Kokpit yazma kutusu. */
export function setDraft(text: string): void {
  cockpit.draft = text;
}

/** Kokpit açılırken bekleyen istemi alır ve siler. */
export function takeDraft(): string {
  const text = cockpit.draft;
  cockpit.draft = '';
  return text;
}

/** Gelenler açık: o ana kadar gelen her şey görüldü. */
export function markSeen(now = Date.now()): void {
  cockpit.seenAt = now;
}

/** Gelenler'de okundu. */
export function markRead(keys: readonly string[]): void {
  const fresh = keys.filter(k => !cockpit.read.includes(k));
  if (fresh.length) cockpit.read = [...cockpit.read, ...fresh].slice(-200);
}

/** Kokpit kartında "Tamam": kart kalkar, Gelenler'de de okundu olur. */
export function dismiss(key: string): void {
  if (!cockpit.dismissed.includes(key)) cockpit.dismissed = [...cockpit.dismissed, key].slice(-100);
  markRead([key]);
}

/** Gelenler'de okunmamış (haptaki rozet ve üst çubukta "Gelenler N"). */
export const away = () => awayCount(cockpit.log, cockpit.seenAt, new Set(cockpit.read));
