// Görünüm profilleri: veri biçimi (Rust profiles.rs), hazır profiller ve küçük ekran çiziminin (Screen.svelte) girdisi.
// Saf fonksiyonlar (tests/profiles.test.ts). Geçiş ve kayıt Rust'tadır; buradaki birleştirme yalnız önizleme içindir.
import { dockLook } from '../dock/pixel-dock';
import { pixelToneById } from '../lib/pixel';
import presets from '../lib/profile-presets.json';
import { surfaceById, themeById, themeOf } from '../lib/theme';
import type { Layout, WidgetLook } from '../lib/types';

export const MAX_PROFILES = 8;
export const MAX_NAME = 24;

export type DockStyle = 'pill' | 'islands' | 'corners' | 'bar';

/** Çizimin okuduğu alanlar. Profilin kaydı, canlı ayarlar ve Dock kaydı hepsi bu biçime uyar; eksik alan varsayılandır. */
export interface Look {
  settings?: {
    appearance?: { layout?: string; theme?: string; surface?: string; pixelTone?: string };
    features?: { widgets?: boolean; widgetsDesktop?: boolean; widgetsEdge?: boolean; widgetLook?: string; notchSide?: string };
    start?: { enabled?: boolean; look?: string };
  } | null;
  dock?: { enabled?: boolean; style?: string; size?: string; theme?: string; zodyHere?: boolean } | null;
}

export interface Profile extends Look {
  id: number;
  name: string;
}

export interface Shown {
  active: number;
  list: Profile[];
}

// ---- Hazır profiller ----

export type PresetId = keyof typeof presets;
export const PRESETS: readonly { id: PresetId; name: string }[] = [
  { id: 'sakin', name: 'Sakin' },
  { id: 'seker', name: 'Piksel Şeker' },
  { id: 'kokpit', name: 'Kokpit' },
  { id: 'saat', name: 'Saat' },
];

type Tree = { [key: string]: unknown };
const isTree = (v: unknown): v is Tree => typeof v === 'object' && v !== null && !Array.isArray(v);

/** `over`'daki alanlar `base`'in üstüne; verilenlere dokunmaz. */
export function merged(base: unknown, over: unknown): unknown {
  if (!isTree(over)) return over;
  const from: Tree = isTree(base) ? base : {};
  const out: Tree = { ...from };
  for (const [key, value] of Object.entries(over)) out[key] = merged(from[key], value);
  return out;
}

/** Hazır profil şu anki görünümün üstüne uygulanır: Dock ve Windows tuşu açıksa açık, kapalıysa kapalı kalır. */
export const withPreset = (live: Look, id: PresetId): Look => merged(live, presets[id]) as Look;

// ---- Adlar ----

export function freshName(list: readonly { name: string }[]): string {
  for (let n = list.length + 1; ; n++) {
    const name = `Profil ${n}`;
    if (!list.some(p => p.name === name)) return name;
  }
}

/** Ad kullanılıyorsa sonuna sıra numarası eklenir; sınırı aşan ad kısalır. */
export function uniqueName(name: string, list: readonly { name: string }[]): string {
  for (let n = 1; ; n++) {
    const end = n === 1 ? '' : ` ${n}`;
    const next = [...name].slice(0, MAX_NAME - end.length).join('').trimEnd() + end;
    if (!list.some(p => p.name === next)) return next;
  }
}

/** Uzun adda "kopyası" sözcüğü kesilmesin diye önce ad kısalır. */
export const copyName = (name: string, list: readonly { name: string }[]): string => uniqueName(`${[...name].slice(0, 14).join('').trimEnd()} kopyası`, list);

// ---- Ada şeridi ----

/** Şeritte yan yana kart: dörde kadar tek sıra, sonrası iki eşit sıra. Tek profil varken yanında "Yeni profil" durur. */
export const stripCols = (count: number): number => (count > 4 ? Math.ceil(count / 2) : Math.max(2, count));
const CARD = { w: 150, h: 115, gap: 10 } as const;
/** Şeridin boyu (px); ada penceresine (740 × 460) sekiz profille de sığar. */
export function stripBox(count: number): { w: number; h: number } {
  const cols = stripCols(count);
  const rows = count > 4 ? 2 : 1;
  return { w: 36 + cols * CARD.w + (cols - 1) * CARD.gap, h: 29 + rows * CARD.h + (rows - 1) * CARD.gap };
}

// ---- Çizim ----

export interface Drawing {
  layout: Layout;
  pixel: boolean;
  accent: string;
  /** Ada, widget ve menülerin zemini. */
  surface: string;
  /** Piksel zemininin kareleri, "r g b". */
  dots: string;
  island: boolean;
  widgets: 'none' | 'desktop' | 'notch';
  widgetLook: WidgetLook;
  notchLeft: boolean;
  dock: DockStyle | null;
  dockPixel: boolean;
  dockAccent: string;
  dockSurface: string;
  compact: boolean;
  start: 'none' | 'island' | 'band';
}

const DOCKS: readonly string[] = ['pill', 'islands', 'corners', 'bar'];
const WIDGET_LOOKS: readonly string[] = ['island', 'black', 'color'];

export function drawing(look: Look): Drawing {
  const a = look.settings?.appearance ?? {};
  const f = look.settings?.features ?? {};
  const d = look.dock ?? {};
  const layout = themeOf(a.layout ?? 'tabs');
  const tone = pixelToneById(a.pixelTone);
  const plain = { accent: themeById(a.theme ?? '').accent, surface: surfaceById(a.surface ?? '').island };
  const square = { accent: tone.accent, surface: tone.sky[1] };
  const pixel = layout.tone !== null;
  const dock = d.enabled ? ((DOCKS.includes(d.style ?? '') ? d.style : 'pill') as DockStyle) : null;
  const dockPixel = dockLook(d.theme, layout.id).pixel;
  const own = dockPixel ? square : plain;
  return {
    layout: layout.id,
    pixel,
    ...(pixel ? square : plain),
    dots: tone.dot,
    // "Zody'yi Dock'ta aç": üstteki ada gizlenir.
    island: !(d.enabled && d.zodyHere),
    widgets: !f.widgets ? 'none' : f.widgetsDesktop ? 'desktop' : f.widgetsEdge !== false ? 'notch' : 'none',
    widgetLook: (WIDGET_LOOKS.includes(f.widgetLook ?? '') ? f.widgetLook : 'island') as WidgetLook,
    notchLeft: f.notchSide === 'left',
    dock,
    dockPixel,
    dockAccent: own.accent,
    dockSurface: own.surface,
    compact: d.size === 'compact',
    start: !look.settings?.start?.enabled ? 'none' : look.settings.start.look === 'band' ? 'band' : 'island',
  };
}
