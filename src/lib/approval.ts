// Onay isteğinin gösterilen metni: kullanıcı neyi onayladığını eksiksiz görsün. Saf fonksiyonlar.
// Metin güvenilmeyen içeriktir (AI aracının komutu): yalnız düz yazı olarak çizilir.

import type { ApprovalRequest, ApprovalRisk } from './types';

/** Denetim karakterleri, sıfır genişlikliler ve yazı yönünü değiştirenler: görünen komut ile gerçek komut farklı olabilir. */
export const HIDDEN = /[\u0000-\u001f\u007f-\u009f\u00ad\u061c\u115f\u1160\u180e\u200b-\u200f\u2028-\u202e\u2060-\u206f\u3164\ufeff\uffa0]/u;
const SHOWN = new RegExp(`(?![\\n\\t])${HIDDEN.source}`, 'gu');

/** Gizli karakterler yerinde görünür olur ("⟨U+202E⟩"); satır sonu ve sekme kalır. */
export const reveal = (text: string): string =>
  text.replace(/\r\n/g, '\n').replace(SHOWN, c => `⟨U+${(c.codePointAt(0) ?? 0).toString(16).toUpperCase().padStart(4, '0')}⟩`);

/** Onay kartında gösterilecek metnin tamamı. */
export const approvalText = (r: Pick<ApprovalRequest, 'detail' | 'full'>): string => reveal(r.full ?? r.detail).trimEnd();

/** Toplu silme, proje dışına yazma ya da zorla push: izin yalnız tam kartta, elle verilir. */
export const risky = (r: Partial<Pick<ApprovalRequest, 'risks'>>): boolean => (r.risks?.length ?? 0) > 0;

/** Uyarı şeridinin bir satırı: ne oluyor (kalın), ardından yol ya da açıklama. Metin güvenilmeyen içerik taşır. */
export function riskLine(r: ApprovalRisk): { what: string; path: string; text: string } {
  const unknown = 'hedefi komuttan anlaşılmıyor';
  if (r.kind === 'push') return { what: 'Zorla push', path: '', text: `${r.target || 'uzak dal'} geçmişinin üstüne yazar` };
  const away = r.outside === true;
  const what = r.link
    ? r.kind === 'delete'
      ? `Bağlantı siliniyor. Gerçek hedefi${away ? ' proje dışında' : ''}`
      : `Bu dosya bir bağlantı. Gerçekte değişecek olan${away ? ', proje dışında' : ''}`
    : r.kind === 'delete'
      ? `${away ? 'Proje dışında ' : ''}${r.bulk ? 'toplu silme' : 'silme'}`
      : 'Proje dışına yazma';
  return { what: what.charAt(0).toUpperCase() + what.slice(1), path: r.target, text: r.target ? '' : unknown };
}

/** Küçük kartın cümlesi: "Riskli komut: silme ve zorla push". */
export function riskSay(r: Pick<ApprovalRequest, 'risks' | 'files'>): string {
  const kinds = new Set(r.risks.map(x => x.kind));
  if (r.files.length && kinds.size === 1 && kinds.has('write')) return r.risks.some(x => x.link) ? 'Riskli dosya: bu bir bağlantı' : 'Riskli dosya: proje dışında';
  if (kinds.size > 2) return 'Riskli komut: silme, yazma, zorla push';
  const NAME = { delete: 'silme', write: 'proje dışına yazma', push: 'zorla push' };
  if (r.risks.every(x => x.link && x.kind === 'write')) return 'Riskli komut: hedef bir bağlantı';
  return `Riskli komut: ${[...kinds].map(k => NAME[k]).join(' ve ')}`;
}

/** Tek satırlık yerde (küçük kart, Kokpit kartı) istek eksiksiz okunabiliyor mu; değilse karar tam kartta verilir.
 * Sığıp sığmadığı ayrıca ölçülür. `…`: metin daha önce kısaltılmış, devamı görünmüyor. */
export function readable(r: Pick<ApprovalRequest, 'action' | 'detail'> & Partial<Pick<ApprovalRequest, 'full' | 'clipped' | 'files' | 'risks'>>): boolean {
  const text = r.detail.trim();
  return text !== '' && !r.full && !r.clipped && !risky(r) && (r.files?.length ?? 0) <= 1 && ![r.action, text].some(t => HIDDEN.test(t) || t.includes('…'));
}
