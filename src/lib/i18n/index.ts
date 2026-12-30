// Arayüz dili. Metnin anahtarı Türkçesidir; sözlükte karşılığı yoksa Türkçesi görünür. Çağrıları derlemede
// scripts/dil/eklenti.mjs ekler, elle yazılmaz. Dil pencere açılırken bir kez okunur: değişince sayfa yenilenir
// (watch.ts), böylece modül düzeyindeki sabit metinler de doğru dilde kurulur.
//
// Yeni dil: bu klasöre `<kod>.json` + `LANGS`'a satır + Rust `LANGS` (src-tauri/src/lang.rs).

export const LANGS = [
  { id: 'tr', name: 'Türkçe', locale: 'tr-TR' },
  // 24 saat düzeni ve gün-ay sırası korunur: saat alanları bu genişliğe göre çizildi.
  { id: 'en', name: 'English', locale: 'en-GB' },
  { id: 'de', name: 'Deutsch', locale: 'de-DE' },
  { id: 'fr', name: 'Français', locale: 'fr-FR' },
  { id: 'es', name: 'Español', locale: 'es-ES' },
  { id: 'pt', name: 'Português (Brasil)', locale: 'pt-BR' },
  { id: 'it', name: 'Italiano', locale: 'it-IT' },
  { id: 'pl', name: 'Polski', locale: 'pl-PL' },
  { id: 'ru', name: 'Русский', locale: 'ru-RU' },
  { id: 'ja', name: '日本語', locale: 'ja-JP' },
  { id: 'ko', name: '한국어', locale: 'ko-KR-u-hc-h23' },
  { id: 'zh', name: '简体中文', locale: 'zh-CN' },
] as const;
export type Lang = (typeof LANGS)[number]['id'];

const KEY = 'zodyvel.lang';

export const known = (id: unknown): Lang => LANGS.find(l => l.id === id)?.id ?? 'tr';

/** Son bilinen dil: sayfa beklemeden doğru dilde açılır, watch.ts Rust'taki ayarla karşılaştırır. */
function start(): Lang {
  try {
    return known(localStorage.getItem(KEY));
  } catch {
    return 'tr';
  }
}

export const lang: Lang = start();
export const locale: string = LANGS.find(l => l.id === lang)!.locale;

export function remember(next: Lang): boolean {
  try {
    localStorage.setItem(KEY, next);
    return localStorage.getItem(KEY) === next;
  } catch {
    // Depolama kapalıysa yenileme sonsuza döner; o zaman dil değişmez.
    return false;
  }
}

const files = import.meta.glob<Record<string, string>>('./*.json', { import: 'default' });
/** Ayarlarda sunulan diller: sözlüğü henüz yazılmamış olan görünmez, Windows o dildeyse İngilizce açılır. */
export const READY = LANGS.filter(l => l.id === 'tr' || `./${l.id}.json` in files);

// Türkçede sözlük yüklenmez, diğerlerinde yalnız seçili dilinki. Bekleme burada: metin kullanan her modül bu dosyadan sonra çalışır.
const dict: Record<string, string> = lang === 'tr' ? {} : ((await (files[`./${lang}.json`] ?? files['./en.json'])?.()) ?? {});

const plural = new Intl.PluralRules(locale);

/**
 * {0} yer tutucuları. Çoğul: "{0} file|{0} files" (tekil|çoğul) ya da Slav dillerinde "tekil|az|çok"; biçimi ilk
 * sayı değeri seçer.
 */
export function format(text: string, args: readonly unknown[], rules: Intl.PluralRules = plural): string {
  if (!args.length) return text;
  const forms = text.split('|');
  let pick = text;
  if (forms.length > 1) {
    const n = args.find(a => a !== '' && a !== null && Number.isFinite(Number(a)));
    const kind = rules.select(Number(n ?? 0));
    pick = kind === 'one' ? forms[0]! : kind === 'few' && forms.length > 2 ? forms[1]! : forms.at(-1)!;
  }
  return pick.replace(/\{(\d)\}/g, (_, i: string) => String(args[Number(i)] ?? ''));
}

export function t(key: string, ...args: unknown[]): string {
  // "@@Dosya" eki yalnız o dosyaya özel çeviridir (ayikla.mjs `own`); sözlükte yoksa genel satıra düşülür.
  const bare = key.split('@@')[0]!;
  return format(dict[key] ?? dict[bare] ?? bare, args);
}
