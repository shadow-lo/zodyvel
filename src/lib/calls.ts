// Adadaki Discord ve WhatsApp aramaları: Rust'ın (src-tauri/src/calls) gönderdiği biçim.
export type CallApp = 'discord' | 'whatsapp';
export type CallOp = 'mic' | 'deaf' | 'leave' | 'open' | 'accept' | 'reject';
/** `calls_action` neden basmadı: arama yok · düğme bulunamadı ya da belirsiz · Windows reddetti · yanıt gelmedi. */
export type CallError = 'gone' | 'unsure' | 'failed' | 'late';

export interface Call {
  app: CallApp;
  /** Güvenilir kaynağı henüz yok: şimdilik hep null. */
  name: string | null;
  /** false: Discord penceresi görünmüyor, mic/deaf son bilinen durum. Kesinmiş gibi gösterilmez. */
  sure: boolean;
  people: number | null;
  /** Başladığı an (ms); null: Zodyvel aramadan sonra başladı. */
  since: number | null;
  /** null: bilinmiyor; asla "açık" gibi gösterilmez. */
  mic: 'on' | 'off' | null;
  deaf: boolean | null;
  /** Basılabilen düğmeler; `open` hep denenebilir. */
  can: Exclude<CallOp, 'open'>[];
}

/** Çalan arama. */
export interface Incoming {
  app: CallApp;
  /** Arayan; yalnız WhatsApp verir. */
  name: string | null;
  /** Boşsa düğmeler okunamıyor (Discord tepside): yalnız uygulama açılabilir. */
  can: ('accept' | 'reject')[];
}

/** Kartlarda yazan sebep. */
export const FAULT: Record<CallError, string> = {
  gone: 'Arama bulunamadı, basılmadı.',
  unsure: 'Düğme bulunamadı, basılmadı.',
  failed: 'Basılamadı. Uygulamadan dene.',
  late: 'Uygulama yanıt vermedi.',
};

const APP_NAME: Record<CallApp, string> = { discord: 'Discord', whatsapp: 'WhatsApp' };
export const appName = (app: CallApp): string => APP_NAME[app];

/** Düğmede gösterilen mikrofon; `sure: false`: hatırlanan ya da bilinmeyen durum. */
export interface MicView {
  mic: 'on' | 'off' | null;
  sure: boolean;
}

/** Yan haptaki tek mikrofon: biri açıksa açık, hepsi kapalıysa kapalı; açık olan yokken biri bilinmiyorsa bilinmiyor. */
export function micOf(calls: readonly Call[]): MicView {
  const mic = calls.some(c => c.mic === 'on') ? 'on' : calls.length && calls.every(c => c.mic === 'off') ? 'off' : null;
  return { mic, sure: mic !== null && calls.every(c => c.sure) };
}

/** Yan haptaki mikrofona basınca hangi aramalara basılır: açık olanlar kapanır; hepsi kapalıysa hepsi açılır. İki
 *  aramadan birinin durumu bilinmiyorsa ve açık olan yoksa hiçbirine basılmaz: biri açılıp biri kapanabilirdi. */
export function micTargets(calls: readonly Call[]): CallApp[] {
  const usable = calls.filter(c => c.can.includes('mic'));
  const open = usable.filter(c => c.mic === 'on');
  const hit = open.length ? open : usable.length === calls.length && (usable.length === 1 || usable.every(c => c.mic === 'off')) ? usable : [];
  return hit.map(c => c.app);
}

/** Aramanın süresi: "4:07", "1:04:07"; başlangıcı bilinmiyorsa boş. */
export function callTime(since: number | null, now: number): string {
  if (since === null) return '';
  const total = Math.max(0, Math.floor((now - since) / 1000));
  const two = (n: number) => String(n).padStart(2, '0');
  const h = Math.floor(total / 3600);
  const m = Math.floor((total % 3600) / 60);
  return h ? `${h}:${two(m)}:${two(total % 60)}` : `${m}:${two(total % 60)}`;
}

/** Haptaki süre: en eski aramanınki; biri bile bilinmiyorsa en eskisi de bilinmez. */
export const oldest = (calls: readonly Call[]): number | null =>
  calls.length && calls.every(c => c.since !== null) ? Math.min(...calls.map(c => c.since!)) : null;

/** Mikrofon noktası: adada zaten görünen arama için ayrıca yanmaz. `app`: Windows'un verdiği uygulama adı. */
export function withoutCalls<T extends { app: string; kind: 'mic' | 'camera' }>(uses: readonly T[], calls: readonly Call[]): readonly T[] {
  if (!calls.length) return uses;
  const names = calls.map(c => c.app);
  const own = (u: T) => u.kind === 'mic' && names.some(n => u.app.toLowerCase().replace(/\.exe$/, '').split(/[ .]/)[0] === n);
  return uses.some(own) ? uses.filter(u => !own(u)) : uses;
}

// --- Boylar (CSS pikseli). Tıklanabilir alan bunlardan hesaplanır, ekrandan ölçülmez.

export interface Box {
  x: number;
  y: number;
  w: number;
  h: number;
}
export const PILL_H = 27;
/** Ana hap ile yan hap arası. */
export const PILL_GAP = 4;
export const CARD_W = 308;
export const CARD_GAP = 6;
// Kartın içi (CallCard.svelte): kenar payı, bir aramanın üst satırı + arası + düğmeleri, notu, iki arama arası.
const CARD_PAD = 10;
const CALL_H = 28 + 9 + 40;
const NOTE_H = 7 + 16;
const SPLIT_H = 10 + 1 + 10;

/** Gelen arama kartı (RingCard.svelte): kişi satırı, arası, düğmeler. */
export const ringHeight = (count: number): number => 2 * CARD_PAD + count * (36 + 10 + 40) + Math.max(0, count - 1) * SPLIT_H;

/** Gelen arama kartının yeri: ana hapın altında ortada; Dock'ta pencerenin sol altında, haplar varsa üstlerinde.
 *  `over`: o anda görünen hapların ya da bildirim kartının yüksekliği. */
export function placeRing(count: number, over: number, win: { w: number; h: number }, dock: boolean): Box {
  const h = ringHeight(count);
  const gap = over > 0 ? over + CARD_GAP : 0;
  return dock ? { x: 0, y: win.h - gap - h, w: CARD_W, h } : { x: (win.w - CARD_W) / 2, y: gap, w: CARD_W, h };
}

/** Yan hap: simge(ler), mikrofon, varsa süre. */
export function pillWidth(count: number, time: string): number {
  const icons = 15 + (count - 1) * 9;
  return 7 + icons + 4 + 24 + (time ? (time.length > 5 ? 50 : time.length > 4 ? 37 : 31) : 0) + 4;
}

/** `notes`: altında açıklama satırı olan arama sayısı. */
export const cardHeight = (count: number, notes: number): number => 2 * CARD_PAD + count * CALL_H + Math.max(0, count - 1) * SPLIT_H + notes * NOTE_H;

/** Yan hapın ve kartının yeri. `main`: ana hapın genişliği (0: ekranda ana hap yok). Üstte ana hap ortadadır; Dock'ta
 *  ikisi pencerenin sol altındadır ve kart hapın üstüne açılır. */
export function place(main: number, pill: number, card: number | null, win: { w: number; h: number }, dock: boolean): { pill: Box; card: Box | null } {
  const left = dock ? main : (win.w + main) / 2;
  const x = Math.min(left + (main > 0 ? PILL_GAP : dock ? 0 : -pill / 2), win.w - pill);
  const y = dock ? win.h - PILL_H : 0;
  if (card === null) return { pill: { x, y, w: pill, h: PILL_H }, card: null };
  return {
    pill: { x, y, w: pill, h: PILL_H },
    card: { x: Math.min(x, win.w - CARD_W), y: dock ? y - CARD_GAP - card : PILL_H + CARD_GAP, w: CARD_W, h: card },
  };
}

/** Kutuları kapsayan alan; boş kutular (ada gizli) sayılmaz. */
export function union(boxes: readonly (Box | null)[]): Box {
  const real = boxes.filter((b): b is Box => b !== null && b.w > 0 && b.h > 0);
  if (!real.length) return { x: 0, y: 0, w: 0, h: 0 };
  const x = Math.min(...real.map(b => b.x));
  const y = Math.min(...real.map(b => b.y));
  return { x, y, w: Math.max(...real.map(b => b.x + b.w)) - x, h: Math.max(...real.map(b => b.y + b.h)) - y };
}
