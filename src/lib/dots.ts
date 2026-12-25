// Zody Dots durum makinesi (Z2; md/ZODY_TEMA_PLANI.md §4 Z2, design/zody-tema.html, analiz/dots/rapor.md).
// Seçilen yön "B + A dokunuşları": 5 noktalı Nabız Hattı, her durum kısa bir hareket cümlesi oynatıp statik bir
// duruşta kalır; iki sıra = iki AI aracı hesabı (limit). A'dan Zody'nin gözleri: beklerken fare gelince bir kez göz
// kırpma, bitince gülümseme. Saf ve testli: noktalara yalnız durum adı ve sayı gider (metin, dosya adı, içerik yok).
// Hareketin tamamı CSS'tedir (ZodyDots.svelte); burada zamanlayıcı, döngü ya da kare yoktur.

import type { ZodyMood } from './types';

export type DotState = 'uyku' | 'bekliyor' | 'dusunuyor' | 'calisiyor' | 'arkada' | 'onay' | 'bildirim' | 'bitti' | 'hata' | 'limit' | 'dinliyor';

export const DOT_STATES: readonly DotState[] = ['uyku', 'bekliyor', 'dusunuyor', 'calisiyor', 'arkada', 'onay', 'bildirim', 'bitti', 'hata', 'limit', 'dinliyor'];

/** Nabız Hattı'ndaki nokta sayısı; limitte her nokta %20 kalan. */
export const DOT_COUNT = 5;
/** Kalan bu yüzdeye inince (ya da altına) limit duruşu görünür (yalnız daha önemli bir şey yokken). */
export const LIMIT_LOW = 20;
/** Kalan bu yüzdenin altındaysa sıra sarı, LIMIT_EMPTY ve altında kırmızı. */
export const LIMIT_WARN = 40;
export const LIMIT_EMPTY = 15;
/** "Bitti" duruşu (gülümseme yayı) bu kadar sürer, sonra beklemeye döner. Tek zamanlayıcı, bir kez. */
export const DONE_HOLD_MS = 4000;
/** Çalışıyor'dan düşünüyor'a iniş bu kadar bekler (hedef bu süre düşünüyor kalırsa iner). AI aracı araçlar arasında
 *  birkaç saniye düşünür; beklemeden her araçta noktalar turuncu nabız ile mor duruş arasında titrerdi. Düşünüyor'dan
 *  çalışıyor'a çıkış hemen olur. */
export const WORK_SETTLE_MS = 3000;

export interface DotInput {
  /** Bekleyen izin/soru istekleri. */
  approvals: number;
  errors: boolean;
  /** Çalışan oturumlar. */
  working: number;
  /** Bunların kaçında şu an bir araç (komut, düzenleme) sürüyor; geri kalanı düşünüyordur. */
  busy: number;
  /** Yanıtlamış, yalnız arka plan işini bekleyen oturumlar (`working`e girmez): noktalar yanar, kıpırdamaz. */
  holding?: number;
  /** Biten oturum var (moodFor `done`). */
  done: boolean;
  /** Çentikteki taze bildirimin Zody hâli (yoksa null). Onay/hata/bitti bildirimi kendi durumuna gider. */
  notice: ZodyMood | null;
  asleep: boolean;
  /** Hesap başına kalan limit yüzdesi (0–100), en çok iki; bilinmeyen null. Limite takılan oturum 0 verir. */
  limits: readonly (number | null)[];
  /** Zody'nin işleri (J1b): çalışan iş "çalışıyor", sonucu bekleyen iş "bildirim" sayılır. */
  jobs?: { running: number; ready: number };
  /** Ses (SES_PLANI S1b): mikrofon açık ('listening') ya da söz yazıya çevriliyor ('thinking'). Kullanıcı tuşa
   *  basılı tutarken mikrofonun açık olduğu her zaman görünmeli: en önce gelir. */
  voice?: 'listening' | 'thinking' | null;
}

const known = (limits: readonly (number | null)[]): number[] => limits.filter((p): p is number => typeof p === 'number' && Number.isFinite(p));

/**
 * Hedef durum (öncelik): ses dinliyor > ses düşünüyor > onay > hata > limite takıldı (%0) > çalışıyor > düşünüyor > arkada iş > bildirim > bitti >
 * limit azaldı (≤ LIMIT_LOW) > uyku > bekliyor. Çalışan oturumlardan biri araç kullanıyorsa "çalışıyor".
 */
export function dotTarget(i: DotInput): DotState {
  const left = known(i.limits);
  if (i.voice === 'listening') return 'dinliyor';
  if (i.voice === 'thinking') return 'dusunuyor';
  if (i.approvals > 0 || i.notice === 'attention') return 'onay';
  if (i.errors || i.notice === 'error') return 'hata';
  if (left.some(p => p <= 0)) return 'limit';
  const jobRun = i.jobs?.running ?? 0;
  if (i.working + jobRun > 0) return i.busy + jobRun > 0 ? 'calisiyor' : 'dusunuyor';
  if ((i.holding ?? 0) > 0) return 'arkada';
  if (i.notice === 'done') return 'bitti';
  if ((i.notice !== null && i.notice !== 'sleep') || (i.jobs?.ready ?? 0) > 0) return 'bildirim';
  if (i.done) return 'bitti';
  if (left.some(p => p <= LIMIT_LOW)) return 'limit';
  return i.asleep ? 'uyku' : 'bekliyor';
}

export interface DotMachine {
  state: DotState;
  /** Bu duruma girilen an (ms). */
  since: number;
  /** "Bitti" bir kez gösterildi; aynı bitiş için yeniden oynamaz (hedef başka bir duruma geçince sıfırlanır). */
  spent: boolean;
  /** Çalışıyor gösterilirken hedefin düşünüyor'a döndüğü an (WORK_SETTLE_MS dolunca iner); yoksa tanımsız. */
  settle?: number;
}

export const DOTS_START: DotMachine = { state: 'bekliyor', since: 0, spent: false };

/**
 * Bir adım: hedefe geçer. Tek istisna "bitti": DONE_HOLD_MS boyunca gülümser, sonra (biten oturum listede
 * dursa da) beklemeye döner ve aynı bitiş için yeniden gülümsemez. Durum değişmezse aynı nesne döner.
 */
export function dotStep(m: DotMachine, target: DotState, now: number): DotMachine {
  if (target === 'bitti') {
    if (m.spent) return m.state === 'bekliyor' ? m : { state: 'bekliyor', since: now, spent: true };
    if (m.state !== 'bitti') return { state: 'bitti', since: now, spent: false };
    return now - m.since >= DONE_HOLD_MS ? { state: 'bekliyor', since: now, spent: true } : m;
  }
  // Araçlar arası kısa düşünme: çalışıyor duruşu WORK_SETTLE_MS boyunca kalır (titreme yok).
  if (m.state === 'calisiyor' && target === 'dusunuyor') {
    if (m.settle === undefined) return { state: m.state, since: m.since, spent: false, settle: now };
    return now - m.settle >= WORK_SETTLE_MS ? { state: target, since: now, spent: false } : m;
  }
  if (m.state === target && !m.spent && m.settle === undefined) return m;
  return { state: target, since: m.state === target ? m.since : now, spent: false };
}

/** Bir sonraki adımın atılacağı an: "bitti" süresi dolunca ya da çalışıyor'dan iniş beklemesi bitince; başka
 *  durumda null (zamanlayıcı kurulmaz). */
export function dotWake(m: DotMachine): number | null {
  if (m.state === 'bitti' && !m.spent) return m.since + DONE_HOLD_MS;
  return m.settle === undefined ? null : m.settle + WORK_SETTLE_MS;
}

export type DotLevel = 'ok' | 'low' | 'empty';

export interface DotRow {
  /** Yanan nokta sayısı (0–DOT_COUNT). */
  lit: number;
  level: DotLevel;
}

/** Kalan yüzdeye göre yanan nokta: 5 nokta = %100, 1 nokta = %1–20, 0: bitti. */
export function litCount(left: number): number {
  if (!Number.isFinite(left) || left <= 0) return 0;
  return Math.min(DOT_COUNT, Math.ceil(Math.min(100, left) / (100 / DOT_COUNT)));
}

export function limitLevel(left: number): DotLevel {
  return left > LIMIT_WARN ? 'ok' : left > LIMIT_EMPTY ? 'low' : 'empty';
}

/**
 * Sıralar: limit durumunda bilinen her hesap için bir sıra (en çok `rows`). Başka durumda tek sıra, beş nokta
 * yanık. İki hesabın limiti biliniyorsa limit dışında da iki ince sıra çizilmez: ikinci sıra yalnız limitte.
 */
export function dotRows(state: DotState, limits: readonly (number | null)[], rows: 1 | 2): DotRow[] {
  if (state !== 'limit') return [{ lit: DOT_COUNT, level: 'ok' }];
  const left = known(limits).slice(0, rows);
  if (!left.length) return [{ lit: DOT_COUNT, level: 'ok' }];
  return left.map(p => ({ lit: litCount(p), level: limitLevel(p) }));
}

/** Sürekli döngüsü olan durumlar (yalnız Tam hareket düzeyinde ve görünürken oynar). Diğerleri tek sefer. */
export const LOOPING: ReadonlySet<DotState> = new Set(['dusunuyor', 'calisiyor']);
/** Çentikte noktaların göründüğü durumlar (17.12.2026): yalnız AI gerçekten bir şey yaparken (düşünüyor,
 *  çalışıyor, onay bekliyor, hata). Boşta, uykuda, limitte, bitince ve AI kullanmayanlarda hapta yalnız gözler. */
export const NOTCH_DOTS: ReadonlySet<DotState> = new Set(['dusunuyor', 'calisiyor', 'arkada', 'onay', 'hata']);

/** Noktaların yanındaki Zody'nin yüzü (A dokunuşu): bitince gülümseme yayı, uykuda kapalı göz. */
export function faceMood(state: DotState): ZodyMood {
  switch (state) {
    case 'uyku':
      return 'sleep';
    case 'dusunuyor':
    case 'calisiyor':
    case 'arkada':
      return 'working';
    case 'dinliyor':
      return 'attention';
    case 'onay':
    case 'limit':
      return 'attention';
    case 'bitti':
      return 'done';
    case 'hata':
      return 'error';
    default:
      return 'idle';
  }
}

/** Ekran okuyucu etiketi (yalnız durum adı; içerik yok). */
export const DOT_LABEL: Record<DotState, string> = {
  uyku: 'Zody uyuyor',
  bekliyor: 'Zody bekliyor',
  dusunuyor: 'Claude düşünüyor',
  calisiyor: 'Claude çalışıyor',
  arkada: 'Arka planda iş sürüyor',
  onay: 'Onay bekleniyor',
  bildirim: 'Yeni bildirim',
  bitti: 'İş bitti',
  hata: 'Bir şey ters gitti',
  limit: 'Limit azaldı',
  dinliyor: 'Zody dinliyor, mikrofon açık',
};
