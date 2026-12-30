// Arama çubuğu (F6) sonuçları. Saf: girdi sorgu ve kaynak listeleri, çıktı sıralı satırlar. Ağ, dosya, IPC yok.
//
// Sıra: yazılan şey bir adresse önce "Adresi aç"; sonra uygulama, Zodyvel kısayolu, Zodyvel ayarı ve Windows ayarı
// eşleşmeleri (puana göre); en sonda her zaman "Tarayıcıda ara". Metin bir hesapsa (calc.ts) liste yok, sonuç çubukta görünür.

import { calculate } from './calc';
import { fold } from './search';

export type QuickKind = 'url' | 'app' | 'shortcut' | 'setting' | 'winset' | 'web';

/** Windows ayarı ya da Denetim Masası görevi (src-tauri/src/winsettings.rs). */
export interface WinSetting {
  id: string;
  name: string;
  /** Bulunduğu yer: "Güç Seçenekleri", "Windows ayarı". */
  hint: string;
  /** Windows'un tanıdığı öbür sözcükler, ";" ile ayrılmış. */
  words: string;
}

export interface QuickItem {
  kind: QuickKind;
  /** app: Başlat menüsü kimliği; shortcut: Zodyvel kısayol kimliği; setting: sayfa kimliği; winset: Windows ayarı kimliği; url/web: metin. */
  id: string;
  title: string;
  hint: string;
}

export interface QuickSources {
  apps: { id: string; name: string; note: string }[];
  shortcuts: { id: string; name: string }[];
  settings: { id: string; name: string }[];
  windows?: readonly WinSetting[];
}

export interface QuickResult {
  /** Metin bir hesapsa sonucu. */
  calc: number | null;
  items: QuickItem[];
}

export const MAX_ITEMS = 6;

/** Ad sorguya ne kadar uyuyor (0: hiç). Tam > baştan > kelime başı > baş harfler > içinde. */
export const score = (name: string, query: string): number => scoreFolded(fold(name), fold(query));

function scoreFolded(n: string, q: string): number {
  if (!q || !n) return 0;
  if (n === q) return 100;
  if (n.startsWith(q)) return 80;
  const words = n.split(/[\s\-_.()]+/).filter(Boolean);
  if (words.some(w => w.startsWith(q))) return 60;
  if (q.length >= 2 && !q.includes(' ') && words.map(w => w[0]).join('').startsWith(q)) return 50;
  if (q.length >= 2 && n.includes(q)) return 30;
  return 0;
}

/** Aramada en çok bu kadar Windows ayarı görünür: uygulama ve dosyalara yer kalsın. */
export const MAX_WINDOWS = 4;
const splitWords = (text: string) => text.split(/[\s\-_.,;/()]+/).filter(Boolean);
/** Katlanmış sözcükler; liste arama açıkken durur, her tuşta yeniden katlanmasın. */
const folded = new WeakMap<WinSetting, { title: string; name: string[]; all: string[] }>();

function wordsOf(s: WinSetting) {
  let w = folded.get(s);
  if (!w) {
    const title = fold(s.name);
    const name = splitWords(title);
    folded.set(s, (w = { title, name, all: [...new Set([...name, ...splitWords(fold(`${s.hint} ${s.words}`))])] }));
  }
  return w;
}

/** Windows ayarının puanı: ad eşleşmesi uygulamanın hemen altında; sonra bütün sözcükleri adında, en sonda
 *  Windows'un kendi sözcüklerinde geçenler. */
export function windowsScore(s: WinSetting, query: string): number {
  const q = fold(query);
  if (q.length < 2) return 0;
  const { title, name, all } = wordsOf(s);
  const v = scoreFolded(title, q);
  // "güç": "Güç planı seçin", "Gücü ayarla"dan önce.
  if (v) return v - (name.includes(q) ? 1 : 2);
  const parts = splitWords(q);
  const every = (words: string[]) => parts.length > 0 && parts.every(p => words.some(w => w.startsWith(p)));
  if (every(name)) return 40;
  return q.length >= 3 && every(all) ? 20 : 0;
}

/** Windows ayarları gelince ya da `ms` geçince biter (Enter bekletilmesin). */
export const soon = (load: Promise<void>, ms = 700): Promise<void> => Promise.race([load, new Promise<void>(done => setTimeout(done, ms))]);

/** Sorguya en çok uyan Windows ayarları. */
export function windowsHits(list: readonly WinSetting[], query: string): { setting: WinSetting; score: number }[] {
  return list
    .map(setting => ({ setting, score: windowsScore(setting, query) }))
    .filter(x => x.score > 0)
    .sort((a, b) => b.score - a.score || a.setting.name.length - b.setting.name.length)
    .slice(0, MAX_WINDOWS);
}

/** "github.com", "https://…", "localhost:5173" gibi bir adres mi; öyleyse açılacak tam adres. */
export function asUrl(query: string): string | null {
  const q = query.trim();
  if (!q || /\s/.test(q) || q.length > 2000) return null;
  if (/^https?:\/\/[^\s/@]+/i.test(q)) return q;
  if (/^localhost(:\d{1,5})?(\/\S*)?$/i.test(q)) return `http://${q}`;
  // alan.adı(.alt)? en az iki harfli bir uzantıyla; sayılar (1.5) ve dosya adları (not.txt) dışarıda kalsın diye
  // uzantı yalnız harf ve bilinen dosya uzantıları reddedilir.
  const m = /^([a-z0-9-]+\.)+([a-z]{2,24})(:\d{1,5})?(\/\S*)?$/i.exec(q);
  if (!m) return null;
  if (/^(exe|lnk|txt|pdf|png|jpe?g|gif|docx?|xlsx?|pptx?|zip|rar|json|js|ts|bat|cmd|ps1|dll|msi|svelte|html?)$/i.test(m[2] ?? '')) return null;
  return `https://${q}`;
}

export function quickResults(query: string, src: QuickSources, limit = MAX_ITEMS): QuickResult {
  const q = query.trim();
  if (!q) return { calc: null, items: [] };
  const calc = calculate(q);
  if (calc !== null) return { calc, items: [] };

  const items: QuickItem[] = [];
  const url = asUrl(q);
  if (url) items.push({ kind: 'url', id: url, title: 'Adresi aç', hint: q });

  type Scored = QuickItem & { score: number };
  const hits: Scored[] = [];
  for (const s of src.shortcuts) {
    const v = score(s.name, q);
    // Kullanıcının kendi eklediği kısayol eşit puanda öne geçer.
    if (v) hits.push({ kind: 'shortcut', id: s.id, title: s.name, hint: 'Zodyvel kısayolu', score: v + 1 });
  }
  for (const a of src.apps) {
    const v = score(a.name, q);
    if (v) hits.push({ kind: 'app', id: a.id, title: a.name, hint: a.note || 'Uygulama', score: v });
  }
  for (const s of src.settings) {
    const v = score(s.name, q);
    if (v) hits.push({ kind: 'setting', id: s.id, title: s.name, hint: 'Zodyvel ayarı', score: v - 1 });
  }
  for (const { setting: s, score: v } of windowsHits(src.windows ?? [], q)) hits.push({ kind: 'winset', id: s.id, title: s.name, hint: s.hint, score: v });
  hits.sort((a, b) => b.score - a.score || a.title.length - b.title.length || a.title.localeCompare(b.title, 'tr'));
  const room = Math.max(0, limit - items.length - 1);
  for (const h of hits.slice(0, room)) items.push({ kind: h.kind, id: h.id, title: h.title, hint: h.hint });

  items.push({ kind: 'web', id: q, title: 'Tarayıcıda ara', hint: `“${q.length > 48 ? `${q.slice(0, 47)}…` : q}”` });
  return { calc: null, items };
}
