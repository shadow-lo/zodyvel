// Ada bildirim kartının içeriği (parts/NoticeCard.svelte): kim, bağlam, cümle ve düğmeler. Saf fonksiyonlar.
// Metinler güvenilmeyen içeriktir (AI aracı, Windows uygulaması): yalnız düz yazı olarak çizilir ve gizli yön/denetim
// karakterleri ayıklanır.

import { HIDDEN, readable, riskSay, risky } from './approval';
import { toolName } from './format';
import type { Notice } from './notice';
import type { ApprovalRequest } from './types';

/** Kart boyu (eskiz: 432×92). Onay kartı biraz geniş: iki düğmenin yanında komut da okunabilsin. */
export const CARD_SIZE = { w: 432, h: 92 };
export const ASK_SIZE = { w: 500, h: 92 };
/** Seçenekleri alta inen soru kartı, "Yaz" kutusu ve "+N sırada" listesinin ek yükseklikleri. */
export const OPTS_H = 42;
export const WRITE_H = 46;
export const ROW_H = 38;
export const LIST_PAD = 10;
/** Engellenen işlemler kartının satırı (iki satır yazı) ve alt boşluğu. */
export const DENIED_ROW_H = 42;
export const DENIED_PAD = 8;
/** Listede en çok bu kadar satır. */
export const MAX_ROWS = 4;
/** Kart gelince düğmeler bu kadar sonra çalışır: o an başka yere tıklayan yanlışlıkla onay vermesin, çift tık sıradaki
 * isteği de cevaplamasın. */
export const ARM_MS = 700;

export type CardAct = 'allow' | 'deny' | 'open' | 'answer' | 'write';
export interface CardButton {
  act: CardAct;
  label: string;
  /** İkinci düğme: renksiz. */
  plain?: boolean;
  /** Sorunun seçeneği: gönderilecek cevap ve açıklaması. */
  value?: string;
  hint?: string;
}
export interface CardView {
  who: string;
  ctx: string;
  say: string;
  /** Onay isteğinde komut ya da dosya (eşaralıklı). */
  code: string;
  buttons: CardButton[];
  /** Düğmeler yazının altında ayrı satırda (uzun seçenekler). */
  below?: boolean;
}

const HIDDEN_ALL = new RegExp(HIDDEN.source, 'gu');

/** Tek satır düz yazı: gizli karakterler boşluk olur, boşluklar teklenir. */
export const plain = (text: string): string => text.replace(HIDDEN_ALL, ' ').replace(/\s+/g, ' ').trim();

/** Kalan karar süresi: "1:30 içinde". Süre dolunca karar aracın kendisine döner. */
export function leftText(until: number | null, now: number): string {
  if (until === null) return '';
  const s = Math.max(0, Math.ceil((until - now) / 1000));
  return s ? `${Math.floor(s / 60)}:${String(s % 60).padStart(2, '0')} içinde` : 'araçta bekliyor';
}

/** Yazının Latin harfi cinsinden boyu: Çince, Japonca ve Korece harfler yaklaşık 1,7 kat geniştir. */
const span = (text: string): number => [...text].reduce((n, ch) => n + (/[\u1100-\u11ff\u2e80-\ua4cf\uac00-\ud7af\uf900-\ufaff\uff00-\uff60]/.test(ch) ? 1.7 : 1), 0);

/** Karttan cevaplanabilen soru: tek soru, tek seçim, 2–4 kısa seçenek. Gizli karakterli ya da sığmayacak kadar uzun
 *  olan adada açılır ("Cevapla"). `below`: seçenekler yazının altına iner. */
export function quickAnswer(r: ApprovalRequest): { question: string; options: { label: string; description: string }[]; below: boolean } | null {
  const q = r.questions[0];
  if (r.kind !== 'question' || !r.actionable || !q || r.questions.length !== 1 || q.multiSelect) return null;
  const { options, question } = q;
  if (options.length < 2 || options.length > 4 || [question, ...options.map(o => o.label)].some(t => HIDDEN.test(t) || !t.trim())) return null;
  const chars = options.reduce((n, o) => n + span(o.label), 0);
  const long = span(question);
  if (options.length === 2 && chars <= 18 && long <= 56) return { question, options, below: false };
  // Alt satır 468 px: harf başına ~7,5 px, düğme başına 32 px kenar ve ara.
  return long <= 105 && chars * 7.5 + options.length * 32 <= 468 ? { question, options, below: true } : null;
}

/** Kartın boyu: iki düğmeli kartlar geniş, seçenekleri alta inen soru daha yüksek. */
export function cardSize(n: Notice, r: ApprovalRequest | null): { w: number; h: number } {
  const quick = r && quickAnswer(r);
  if (quick) return { w: ASK_SIZE.w, h: ASK_SIZE.h + (quick.below ? OPTS_H : 0) };
  return r?.kind === 'permission' || n.ai || n.denied ? ASK_SIZE : CARD_SIZE;
}

export function cardView(n: Notice, r: ApprovalRequest | null, fits = true, canWrite = false): CardView {
  if (n.win) {
    // Windows bildirimi: başlık (çoğunlukla gönderen) bağlam, metin cümle olur. Metin yoksa başlık cümledir.
    const [head, text] = [plain(n.title), plain(n.detail)];
    return { who: plain(n.win.app) || 'Windows', ctx: text ? head : '', say: text || head || 'Yeni bildirim', code: '', buttons: [{ act: 'open', label: 'Aç' }] };
  }
  const base = { who: 'Zody', ctx: plain(n.detail), say: plain(n.title), code: '' };
  // Engellenenler: düğmeler listedeki satırlarda.
  if (n.denied) return { who: plain(n.title), ctx: 'otomatik mod', say: plain(n.detail), code: '', buttons: [] };
  if (n.ai && !r) {
    const open: CardButton = { act: 'open', label: n.mood === 'error' ? 'Hatayı aç' : n.open?.section === 'changed' ? 'Farkı gör' : 'Aç' };
    return { who: plain(n.ai.project), ctx: plain(n.ai.meta), say: plain(n.ai.said) || base.say, code: '', buttons: canWrite ? [{ act: 'write', label: 'Yaz', plain: true }, open] : [open] };
  }
  if (r) {
    base.who = plain(r.project) || 'Zody';
    base.ctx = r.actionable ? toolName(r.tool) : 'araçta bekliyor';
  }
  if (!r) return { ...base, buttons: n.quick ? [] : [{ act: 'open', label: 'Aç' }] };
  if (!r.actionable) return { ...base, buttons: [{ act: 'open', label: 'Aç' }] };
  if (r.kind === 'question') {
    const quick = quickAnswer(r);
    const say = plain(r.questions[0]?.question ?? '') || base.say;
    if (!quick) return { ...base, say, buttons: [{ act: 'open', label: 'Cevapla' }] };
    const buttons = quick.options.map((o, i): CardButton => ({ act: 'answer', label: plain(o.label), plain: i > 0, value: o.label, hint: plain(o.description) }));
    return { ...base, say, buttons, below: quick.below };
  }
  if (r.kind === 'plan') return { ...base, buttons: [{ act: 'open', label: 'Planı oku' }] };
  return {
    ...base,
    say: risky(r) ? riskSay(r) : plain(r.action) || base.say,
    code: plain(r.detail),
    buttons: [
      { act: 'deny', label: 'Reddet', plain: true },
      readable(r) && fits ? { act: 'allow', label: 'Onayla' } : { act: 'open', label: 'İncele' },
    ],
  };
}
