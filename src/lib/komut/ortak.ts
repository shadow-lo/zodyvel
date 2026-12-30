// Dil dosyalarının ortak yardımcıları. Saf.

// JavaScript'in \b ve \w'si yalnız ASCII bilir ("şarkı"daki ş sözcük harfi sayılmaz). Kurallar okunaklı
// kalsın diye \b/\w ile yazılır, burada Unicode harf sınıflarına çevrilir (bir kez, önbellekli).
const L = '[\\p{L}\\p{N}]';
const B = `(?:(?<=${L})(?!${L})|(?<!${L})(?=${L}))`;
const cache = new Map<string, RegExp>();
export function U(re: RegExp): RegExp {
  const key = `${re.source}/${re.flags}`;
  let out = cache.get(key);
  if (!out) {
    // Köşeli ayraç içindeki \w iç içe sınıf olamaz; kurallarda kullanılmaz.
    out = new RegExp(re.source.replace(/\\b/g, B).replace(/\\w/g, L), re.flags.includes('u') ? re.flags : `${re.flags}u`);
    cache.set(key, out);
  }
  return out;
}
export const has = (t: string, re: RegExp) => U(re).test(t);
export const find = (t: string, re: RegExp) => t.match(U(re));

export const pad = (n: number) => String(n).padStart(2, '0');
export const cap = (s: string, lang: string) => (s ? s[0]!.toLocaleUpperCase(lang) + s.slice(1) : s);

/** Küçük harf, noktalama boşluğa (depo adındaki '/' korunur). */
export function fold(text: string, lang: string): string {
  return text
    .toLocaleLowerCase(lang)
    .replace(/[’`´]/g, "'")
    .replace(/[!?;,.:"“”()[\]{}…。、！？；，：「」『』《》¿¡«»„]/g, ' ')
    .replace(/\s+/g, ' ')
    .trim();
}

/**
 * Noktalama boşluğa, büyük/küçük harf korunur (iş metni "README" kalsın). Tam genişlikte rakam ve harf (Japonca,
 * Çince klavye) düz olur; saatteki ':' ile sayı içindeki '.' ve ',' kalır.
 */
export function clean(text: string): string {
  return text
    .normalize('NFKC')
    .replace(/[’‘`´]/g, "'")
    .replace(/[!?;"“”„«»¿¡()[\]{}…。、「」『』《》]/g, ' ')
    .replace(/[.,](?!\d)|(?<!\d)[.,]/g, ' ')
    .replace(/\s+/g, ' ')
    .trim();
}

/** "#Zodyvels" etiketi ve etiketsiz metin. */
export function hashTag(text: string): { tag?: string; rest: string } {
  const m = text.match(/(?:^|\s)#([^\s#:]+)/u);
  return m ? { tag: m[1]!, rest: text.replace(m[0], ' ').replace(/\s+/g, ' ').trim() } : { rest: text };
}

/** Sırayla dener: ilk uyan kalıbın `text` grubu. */
export function captured(text: string, patterns: readonly RegExp[]): string | null {
  for (const re of patterns) {
    const got = text.match(U(re))?.groups?.text?.replace(/^[:\-\s]+/, '').trim();
    if (got) return got;
  }
  return null;
}

/** `JobWhen.days` maskeleri: bit 0 = Pazartesi … bit 6 = Pazar. */
export const EVERY = 0x7f;
export const WEEKDAYS = 0x1f;
export const WEEKEND = 0x60;
