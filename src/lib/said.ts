// Ajanın son cevabından bildirim kartına tek cümle: "Bitti!" yerine ne olduğu ("Giriş hatası düzeldi, 12 test geçti").
// Saf fonksiyon; metin yalnız bellekte ve düz yazı olarak kullanılır, hiçbir yere yazılmaz.

const MAX = 90;
/** "Bitti.", "Tamam!" gibi hiçbir şey anlatmayan kısa giriş cümlesi. */
const FILLER = 14;

/** Markdown işaretleri atılmış, anlamlı satırlar. */
function lines(reply: string): string[] {
  return reply
    .replace(/```[\s\S]*?(?:```|$)/g, '\n')
    .split('\n')
    .filter(l => !/^\s*(?:\||[-*_=]{3,}\s*$)/.test(l))
    .map(l =>
      l
        .replace(/^\s*(?:#{1,6}\s+|>\s*|[-*+]\s+(?:\[[ x]\]\s+)?|\d+[.)]\s+)/i, '')
        .replace(/!?\[([^\]]*)\]\([^)]*\)/g, '$1')
        .replace(/[`*]|(?<![\p{L}\d])_+|_+(?![\p{L}\d])/gu, '')
        .replace(/\s+/g, ' ')
        .trim(),
    )
    .filter(l => /[\p{L}\d]/u.test(l));
}

/** Cevabın ilk anlamlı cümlesi; en çok `max` karakter, kısaltılırsa sözcük sonunda "…". Yoksa boş. */
export function saidLine(reply: string | null, max = MAX): string {
  if (!reply) return '';
  // Nokta ardından büyük harf gelirse cümle biter: "auth.ts, 42. satır" bölünmez.
  const all = lines(reply).flatMap(l => l.split(/(?<=[.!?…])\s+(?=["“(]?\p{Lu})/u));
  const pick = all.find(s => s.length > FILLER && !s.endsWith(':')) ?? all[0] ?? '';
  const text = pick.replace(/(?<!\.)\.$/, '');
  if (text.length <= max) return text;
  const cut = text.slice(0, max - 1);
  const word = cut.lastIndexOf(' ');
  return `${(word > max / 2 ? cut.slice(0, word) : cut).replace(/[\s,;:.]+$/, '')}…`;
}
