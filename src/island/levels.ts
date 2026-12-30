import type { Level } from '../lib/island-machine';
import { hasSubs, locate } from '../lib/groups';
import { isFixed, tabDef, TABS, type Size, type Tab } from '../lib/tabs';
import { themeOf } from '../lib/theme';
import type { Layout } from '../lib/types';
import GEOMETRY from '../lib/geometry.json';

export type { Size };

/** Ada penceresi: Rust ile tek kaynak (src/lib/geometry.json; build.rs aynı dosyadan sabit üretir). */
export const WINDOW: Size = { w: GEOMETRY.windowW, h: GEOMETRY.windowH };

/** Boştaki siyah şerit: sekmelerin yalnız en üstündeki birkaç pikseli kaplar. */
export const NOTCH: Size = { w: GEOMETRY.notchW, h: GEOMETRY.notchH };
/** "Zody'yi Dock'ta aç" seçiliyken kapalı ada: ekranda hiçbir şey yok. */
export const HIDDEN: Size = { w: 0, h: 0 };
export const MINI: Size = { w: 620, h: 190 };

/** Küçük tema (Sade): bütün sekmeler bu tek boyda açılır, geçişte ada oynamaz. */
export const COMPACT: Size = { w: 420, h: 196 };

/** Açık ada: AI minisi 620×190; sabit sekmeler (K11) ve AI ayrıntısı boylarını kayıttan (tabs.ts) alır.
 * Seviye 0'da `notch` verilirse çentik o boydadır (canlı çentik, ara boy, Bitiş; lib/live.ts). `extra`: Z3 ilk
 * açılan alanın kısa satırları için AI minisine eklenen boy (lib/glance.ts). `home`: Karşılama Ekranı'nın kendi boyu. */
export function sizeFor(level: Level, tab: Tab, notch: Size | null = null, layout: Layout = 'zody', extra = 0, home: Size | null = null): Size {
  if (level === 0) return notch ?? NOTCH;
  if (level === 1 && themeOf(layout).compact) return COMPACT;
  const gap = flatGap(layout);
  if (level === 1 && !isFixed(tab)) {
    const mini = tab === 'ai' && home ? home : tab === 'ai' && extra !== 0 ? { w: MINI.w, h: Math.min(WINDOW.h, MINI.h + extra) } : MINI;
    return gap ? { w: mini.w, h: Math.min(WINDOW.h, mini.h + gap) } : mini;
  }
  const s = tabDef(tab).size;
  if (gap) return { w: s.w, h: FLAT_TALL.has(tab) ? FLAT_H.tall : FLAT_H.short };
  return hasSubRow(level, tab, layout) ? { w: s.w, h: Math.min(WINDOW.h, s.h + SUB_ROW) } : s;
}

/** Üst çubuk (Sade B Ü1): gruplar satırı 36 px; ayrıntıda alt sayfa satırı 28 px daha (Zody grubunda yok, tek
 * sayfa). Ekranlar gövdeyi `calc(100% - var(--bar-h, 36px))` ile alır; pencere boyu satır kadar uzar (en çok WINDOW). */
export const BAR = 36;
export const SUB_ROW = 28;
/** Sekmeler teması (design/sekmeler-v2.html A, 22.12.2026): ada yalnız iki boy kullanır, sekme geçişinde her
 * seferinde başka boya zıplamaz. Listesi uzun ya da iki sütunlu ekranlar yüksek, diğerleri kısa. */
export const FLAT_H = { short: 320, tall: 440 } as const;
const FLAT_TALL: ReadonlySet<Tab> = new Set<Tab>(['ai', 'zody', 'agenda', 'modes', 'mail', 'shelf']);
/** Sekmeler teması: cam kapsüllü simge çubuğu ile altındaki ekran arasında nefes payı (TabsBar 36 + 10 = 46 px
 * yüksekliğinde). Kapsül gölgesi 36 px'lik çubuktan taşıp kartların üstüne biniyordu. Ada boyu da bu kadar uzar. */
export const FLAT_GAP = 10;
const flatGap = (layout: Layout) => (themeOf(layout).groups === 'flat' ? FLAT_GAP : 0);

/** Alt sayfa satırı: yalnız ayrıntı ekranlarında (mini AI hariç) ve birden çok sayfası olabilen gruplarda
 * (Zody ve Kokpit'in Kokpit grubu tek sayfa). */
export function hasSubRow(level: Level, tab: Tab, layout: Layout = 'zody'): boolean {
  if (level === 0 || (level === 1 && !isFixed(tab))) return false;
  // T2 Sekmeler: grup ve alt sayfa yok.
  if (themeOf(layout).groups === 'flat') return false;
  return hasSubs(locate(tab, null, layout).group, layout);
}

export function barFor(level: Level, tab: Tab, layout: Layout = 'zody'): number {
  return BAR + (hasSubRow(level, tab, layout) ? SUB_ROW : 0) + (level === 0 ? 0 : flatGap(layout));
}

/** En büyük açık boy: pencere (WINDOW) bunu taşma payıyla birlikte kapsamalı. */
export const LARGEST: Size = TABS.reduce((m, t) => ({ w: Math.max(m.w, t.size.w), h: Math.max(m.h, t.size.h) }), MINI);

/** Açılma/büyüme animasyonunun süresi (ms): yaylı eğri, sonunda hafif taşıp yerine oturur. */
export const MORPH_MS = 560;
/** Kapanma/küçülme süresi (ms): taşma yok, hızlı. */
export const SHRINK_MS = 260;
/** Yay eğrisinin en çok taşması (≈%5,4). Pencere bölgesi animasyon sürerken bu payı da kapsar. */
export const OVERSHOOT = { w: 16, h: 24 };

/** Alt köşe yarıçapı: boştaki şerit hafif, çentik yüksekliğin yarısı, açık ada en çok 22. Rust `radius_for`
 * ile aynı kural ve aynı sayılar (geometry.json). */
export function radiusFor(s: Size): number {
  return s.h <= GEOMETRY.radiusThinMaxH ? GEOMETRY.radiusThin : Math.min(s.h / 2, GEOMETRY.radiusMax);
}

/** Kırpma dikdörtgeninin pencere kenarlarına uzaklığı (clip-path: inset sırasıyla). */
export type Inset = { t: number; r: number; b: number; l: number };
/** Ada pencerenin üst ortasında, Dock'ta (`dock`) sol altında bir kırpma dikdörtgeni olarak çizilir. Rust `anchored`
 * ile aynı kural. */
export function insetFor(s: Size, dock = false): Inset {
  const x = Math.max(0, WINDOW.w - s.w);
  const y = Math.max(0, WINDOW.h - s.h);
  return dock ? { t: y, r: x, b: 0, l: 0 } : { t: 0, r: x / 2, b: y, l: x / 2 };
}

/** Animasyon sürerken bildirilecek alan: eski ve yeni alanın birleşimi, büyürken taşma payıyla. */
export function morphArea(from: Size, to: Size): Size {
  const grow = to.w > from.w || to.h > from.h;
  const w = Math.max(from.w, to.w) + (grow ? OVERSHOOT.w : 0);
  const h = Math.max(from.h, to.h) + (grow ? OVERSHOOT.h : 0);
  return { w: Math.min(WINDOW.w, w), h: Math.min(WINDOW.h, h) };
}
