// Mikrofon ve kamera noktası (Ayarlar › Ada; Rust: src-tauri/src/privacy.rs). Saf mantık: hangi renk yanar, kullanım
// bitince ne kadar daha durur, karttaki satırlar. Uygulama adları yalnız bellekte; kayda ya da diske yazılmaz.
import { minutesText } from './today';

/** Rust'taki `Use` ile aynı. */
export interface PrivacyUse {
  app: string;
  kind: 'mic' | 'camera';
  /** Başladığı an (ms); izleme başlamadan açıksa bilinmez. */
  since: number | null;
}
/** Noktanın rengi: yalnız mikrofon, yalnız kamera, ikisi birden. */
export type PrivacyState = 'mic' | 'cam' | 'both';
/** Ekrandaki kullanım; `gone`: bittiği an, nokta LINGER_MS daha yanar. */
export interface HeldUse extends PrivacyUse {
  gone: number | null;
}

/** Kısa kesintide (sessize alma, aygıt değişimi) nokta yanıp sönmesin. */
export const LINGER_MS = 1000;
/** Nokta yandıktan sonra bu süre içinde çizilen kopyası belirir; sonradan çizilen (hap değişti, ada açıldı) hazır gelir. */
export const FRESH_MS = 600;
export const MAX_ROWS = 4;

const same = (a: PrivacyUse, b: PrivacyUse) => a.app === b.app && a.kind === b.kind;
const earlier = (a: number | null, b: number | null) => (a === null || b === null ? null : Math.min(a, b));

/** Aynı uygulamanın aynı kullanımı (birden çok süreç) tek satırdır; en eski başlangıç kalır. */
function merge(uses: readonly PrivacyUse[]): PrivacyUse[] {
  const out: PrivacyUse[] = [];
  for (const u of uses) {
    const known = out.find(o => same(o, u));
    if (known) known.since = earlier(known.since, u.since);
    else out.push({ app: u.app, kind: u.kind, since: u.since });
  }
  return out;
}

/** Yeni liste geldi: başlayan hemen eklenir, biten LINGER_MS boyunca durur, bu sürede geri gelen kaldığı yerden sürer. */
export function step(prev: readonly HeldUse[], next: readonly PrivacyUse[], now: number): HeldUse[] {
  const live = merge(next);
  const kept = sweep(prev, now).map(p => {
    const u = live.find(l => same(l, p));
    return u ? { ...u, since: earlier(p.since, u.since), gone: null } : { ...p, gone: p.gone ?? now };
  });
  return [...kept, ...live.filter(l => !kept.some(k => same(k, l))).map(l => ({ ...l, gone: null }))];
}

/** Süresi dolanları düşürür. */
export const sweep = (held: readonly HeldUse[], now: number): HeldUse[] => held.filter(h => h.gone === null || now - h.gone < LINGER_MS);

/** Sıradaki düşürme anı; yoksa null (zamanlayıcı kurulmaz). */
export function sweepAt(held: readonly HeldUse[]): number | null {
  const gone = held.flatMap(h => (h.gone === null ? [] : [h.gone]));
  return gone.length ? Math.min(...gone) + LINGER_MS : null;
}

export function privacyState(uses: readonly PrivacyUse[]): PrivacyState | null {
  const mic = uses.some(u => u.kind === 'mic');
  const cam = uses.some(u => u.kind === 'camera');
  return mic && cam ? 'both' : mic ? 'mic' : cam ? 'cam' : null;
}

/** Karttaki süre; başlangıcı bilinmiyorsa boş. */
export function usedFor(since: number | null, now: number): string {
  if (since === null) return '';
  const minutes = Math.floor((now - since) / 60_000);
  return minutes < 1 ? 'şimdi' : minutesText(minutes);
}

/** Kart: genişlik sabit, boy satır sayısından (ada bu boya göre kırpılır). */
export const CARD_W = 236;
const ROW_H = 22;
const CARD_PAD = 16;
export const cardHeight = (uses: number) => Math.min(uses, MAX_ROWS + 1) * ROW_H + CARD_PAD;
