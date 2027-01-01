// Ayarlarda arama: sayfalar ve satırlar (settings/rows.ts) düz bir dizindir; satır eski adıyla ve eş anlamlılarıyla da
// bulunur. Eşleştirme Türkçe harfleri katlar: "ışık" = "ISIK" = "isik", "şeker" = "seker", "İğne" = "igne".

export interface Source {
  /** page: sayfanın kendisi · row: sayfadaki bir ayar. */
  kind: 'page' | 'row';
  /** Satırın kimliği; sayfa girdisinde sayfanınki. */
  id: string;
  page: string;
  title: string;
  hint?: string;
  /** Sonucun sağındaki yazı: ayarın bulunduğu yer. */
  where: string;
  /** Eski adları ve eş anlamlıları. */
  also?: readonly string[];
}

export interface Entry extends Source {
  /** Katlanmış arama metinleri. */
  fTitle: string;
  fAlso: string;
  fWhere: string;
  fHint: string;
}

export type Hit = Entry & { score: number };

/** Küçük harfe, aksansız ve ı→i yapar (ł, ß, œ gibi ayrışmayan harfler elle); eşleştirme bununla yapılır. */
export function fold(text: string): string {
  return text
    .toLocaleLowerCase('tr')
    .normalize('NFD')
    .replace(/\p{M}/gu, '')
    .replace(/ı/g, 'i')
    .replace(/ł/g, 'l')
    .replace(/ß/g, 'ss')
    .replace(/œ/g, 'oe')
    .replace(/\s+/g, ' ')
    .trim();
}

/** Kesme işareti yazılmadan da bulunsun: "zodynin" = "Zody'nin". */
const plain = (text: string): string => fold(text.replace(/['’]/g, ''));

export function buildIndex(sources: readonly Source[]): Entry[] {
  return sources.map(e => ({ ...e, fTitle: plain(e.title), fAlso: plain((e.also ?? []).join(' ')), fWhere: plain(e.where), fHint: plain(e.hint ?? '') }));
}

/** Her sözcük bir yerde geçmeli; ad, sonra eski ad ve eş anlamlı, sonra yer ve açıklama. Eşleşmeyen: null. */
function score(e: Entry, words: string[]): number | null {
  let total = 0;
  for (const w of words) {
    if (e.fTitle.startsWith(w)) total += 0;
    else if (e.fTitle.split(' ').some(t => t.startsWith(w))) total += 1;
    else if (e.fTitle.includes(w)) total += 2;
    else if (e.fAlso.includes(w)) total += 3;
    else if (e.fWhere.includes(w)) total += 4;
    else if (e.fHint.includes(w)) total += 5;
    else return null;
  }
  // Sayfa girdisi aynı puanda satırdan önce.
  return total * 2 + (e.kind === 'page' ? 0 : 1);
}

export function search(index: readonly Entry[], query: string, limit = 8): Hit[] {
  const words = plain(query).split(' ').filter(Boolean);
  if (!words.length) return [];
  const hits: Hit[] = [];
  for (const e of index) {
    const s = score(e, words);
    if (s !== null) hits.push({ ...e, score: s });
  }
  // Array.sort kararlı: puanı eşit olanlar sayfa sırasını korur.
  return hits.sort((a, b) => a.score - b.score).slice(0, limit);
}
