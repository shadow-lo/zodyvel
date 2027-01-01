import { pixelToneById, PIXEL_TONES, toneVars, type PixelTone } from './pixel';
import type { Layout } from './types';

// Tema (K1, Z1): Zody, Saat, Kokpit (appearance.layout; kayıt aşağıda THEME_DEFS). Renk tonu temanın altında
// seçilir: vurgu rengi (THEMES, appearance.theme) ve ada rengi (SURFACES, appearance.surface); alan adları eski
// dosyalarla uyum için değişmedi.
//
// Renk tonu: vurgu rengi (anahtarlar, seçili simge, zamanlayıcı, Zody'nin çerçevesi) ve ada zemini (varsayılan Kara).
// Durum renkleri (onay turuncu, bitti yeşil, hata kırmızı, müzik mercan) her temada aynı kalır.
// Ada ve ayarlar penceresi aynı fonksiyonla boyanır; değişiklik settings://changed ile ikisine de ulaşır.

export interface Theme {
  id: string;
  name: string;
  note: string;
  accent: string;
  accentSoft: string;
  accent2: string;
  onAccent: string;
}

export interface Surface {
  id: string;
  name: string;
  island: string;
  bg: string;
}

export const THEMES: Theme[] = [
  { id: 'gece', name: 'Gece', note: 'mor + turkuaz', accent: '#8b7cff', accentSoft: '#b3a8ff', accent2: '#6fe3cf', onAccent: '#140f33' },
  { id: 'okyanus', name: 'Okyanus', note: 'mavi + deniz yeşili', accent: '#4fa8ff', accentSoft: '#9ccbff', accent2: '#5ee6d0', onAccent: '#04182e' },
  { id: 'gunbatimi', name: 'Gün batımı', note: 'mercan + altın', accent: '#ff8a65', accentSoft: '#ffb9a1', accent2: '#ffc46b', onAccent: '#2b0f08' },
  { id: 'orman', name: 'Orman', note: 'yeşil + limon', accent: '#4fcf86', accentSoft: '#9ee6bb', accent2: '#c4e46b', onAccent: '#052b14' },
  { id: 'gul', name: 'Gül', note: 'pembe + lavanta', accent: '#ff7eb6', accentSoft: '#ffb3d4', accent2: '#b98cff', onAccent: '#2e0a1c' },
  { id: 'grafit', name: 'Grafit', note: 'renksiz, sade', accent: '#c9ceda', accentSoft: '#e3e6ee', accent2: '#8f96a8', onAccent: '#14161d' },
];

export const SURFACES: Surface[] = [
  { id: 'siyah', name: 'Kara', island: '#000', bg: '#0a0a0d' },
  { id: 'grafit', name: 'Grafit', island: '#17191f', bg: '#131519' },
  { id: 'lacivert', name: 'Gece mavisi', island: '#0a1020', bg: '#0c1222' },
];

// ---- Tema kaydı (Z1, DERIN 4.5; design/zody-tema.html) ----
//
// Zody kök temadır ve varsayılandır. Zody'nin bütün token'ları (renk, köşe, aralık, süre, eğri, Dots ölçüleri)
// src/styles/base.css `:root`'ta durur; Saat ve Kokpit `extends: 'zody'` ile ondan türer ve yalnız farklı olan
// token'ları `tokens` alanında taşır. Böylece Zody'de yapılan arayüz güncellemesi (base.css'te bir değer)
// kendiliğinden diğer temalara da geçer. Düzen farkları (ana ekran, sekme grupları, karşılama turu) da tema
// tanımındadır: kod `layout === 'cockpit'` diye sormaz, `themeOf(layout).home` gibi bir özelliğe bakar.

/** CSS özel özelliği adı (`--card-r` gibi). */
export type TokenName = `--${string}`;

/** Zody Dots yerleşimi (Z2 çizer). Seçilen yön "B + A dokunuşları": 5 nokta, iki sıra = iki hesap; A'dan göz
 *  kırpma ve "bitti" gülümsemesi. Yalnız durum adı ve sayı alır (metin yok). */
export interface DotsSlot {
  kind: 'pulse';
  count: number;
  rows: 1 | 2;
  blink: boolean;
  smile: boolean;
}

export interface ThemeDef {
  id: Layout;
  name: string;
  note: string;
  /** Yeni tema rozeti. */
  fresh?: boolean;
  /** Türediği tema (kök Zody'de yok). Tanımlanmayan her alan ve token oradan gelir. */
  extends?: Layout;
  /** Temanın kendi ana ekranı (sekme çubuğunda en solda ve üzerine gelince açılan): yok, Saat ya da Kokpit. */
  home?: 'clock' | 'cockpit' | null;
  /** Sekme grupları: Zody/Saat düzeni, Kokpit düzeni (lib/groups.ts) ya da T2 Sekmeler teması: grup yok, her sekme
   *  tek simge (lib/tabbar.ts, TabsBar.svelte); AI de tek ekran (mini yok). */
  groups?: 'classic' | 'cockpit' | 'flat';
  /** İlk açılış turu: klasik üç adım, Kokpit uyanışı + kurulum listesi ya da "Hello" + kurulum listesi (Sekmeler). */
  tour?: 'classic' | 'cockpit' | 'list';
  /** Zody Dots'un yeri; null: bu temada Dots yok. */
  dots?: DotsSlot | null;
  /** Küçük ada: bütün sekmeler tek küçük boyda açılır (levels.ts COMPACT), çubuk kısa sabit bir listedir, kalanı
   *  "…" ızgarasında (lib/sade.ts). Yalnız sığmayan onay AI ekranını büyük açar. */
  compact?: boolean;
  /** Açık panel buzlu cam olabilir (ada camı, Görünüm › Ada zemini). Yalnız bu temalarda seçenek görünür. */
  glass?: boolean;
  /** Temanın kendi renkleri (Piksel): kullanıcının vurgu ve ada rengi yerine bunlar yazılır, seçimi silinmez. Dolu
   *  olması temanın kare çizimle (zemin, simge, Zody, rakam) gösterildiğini de söyler. */
  tone?: readonly PixelTone[] | null;
  /** Zody'ye göre farklı token'lar (base.css `:root` değerlerinin üstüne yazılır). */
  tokens?: Readonly<Record<TokenName, string>>;
}

/** Çözülmüş tema: zincirdeki bütün alanlar dolu, token'lar birleşmiş. */
export type ResolvedTheme = Required<Omit<ThemeDef, 'extends' | 'fresh'>> & { fresh: boolean };

/** Ayarlar › Görünüm'deki tema kartları (sıra da bu). İlki kök ve varsayılan. */
export const THEME_DEFS: readonly ThemeDef[] = [
  {
    id: 'zody',
    name: 'Zody',
    note: 'Varsayılan. Sade asistan: üzerine gelince Zody ve mini AI, sık kullanılan hemen elinde.',
    home: null,
    groups: 'classic',
    tour: 'classic',
    dots: { kind: 'pulse', count: 5, rows: 2, blink: true, smile: true },
    tokens: {},
  },
  { id: 'clock', name: 'Saat', note: 'Ana ekran büyük saat ve günün kartları.', extends: 'zody', home: 'clock' },
  {
    id: 'cockpit',
    name: 'Kokpit',
    note: 'AI oturumları önde, Gelenler ve Bağlam (Raf + istemler) sayfaları.',
    fresh: true,
    extends: 'zody',
    home: 'cockpit',
    groups: 'cockpit',
    tour: 'cockpit',
  },
  // T2 (design/tema-sekmeler.html §1, 14.12.2026): üstte yalnız simgelerden tek sıra sekme, yazı yok. İlk
  // sekme Zody'nin yüzü (AI Yöneticisi), sıra Ayarlar › Modüller'den. Ada açılınca doğrudan panel (mini yok).
  {
    id: 'tabs',
    name: 'Sekmeler',
    note: 'Üstte tek sıra sekme: her özellik tek tıkla, sıra Ayarlar › Ada › Sekmeler ve sırası sayfasında.',
    fresh: true,
    extends: 'zody',
    groups: 'flat',
    tour: 'list',
    glass: true,
  },
  // Sade (28.12.2026): Sekmeler'in rengi ve şekli aynen; küçük boy, her ekranda tek konu (views/sade/).
  {
    id: 'sade',
    name: 'Sade',
    note: 'Sekmeler\'in küçük hâli: her ekranda tek konu, kart yok.',
    fresh: true,
    extends: 'tabs',
    compact: true,
  },
  // Piksel (design/piksel/piksel-tema.html, 24.12.2026): Sekmeler'in yerleşimi ve davranışı aynen; koyu kareli
  // zemin, küçük karelerden simge, Zody ve rakamlar. Rengi kendinden (lib/pixel.ts), stilleri styles/pixel.css.
  {
    id: 'pixel',
    name: 'Piksel',
    note: 'Sekmeler düzeni, küçük karelerden simgeler ve Zody. Rengi kendinden: Gümüş ya da Şeker.',
    fresh: true,
    extends: 'tabs',
    glass: false,
    tone: PIXEL_TONES,
  },
];

/** Eski ad (Görünüm, kurulum listesi, arama dizini). */
export const LAYOUTS = THEME_DEFS;
export type LayoutDef = ThemeDef;

export const layoutById = (id: string): ThemeDef => THEME_DEFS.find(l => l.id === id) ?? THEME_DEFS[0]!;

/** Temayı zinciriyle çözer (kök Zody). Bilinmeyen kimlik Zody olur; döngü varsa kökte durur. */
export function resolveTheme(id: string): ResolvedTheme {
  const chain: ThemeDef[] = [];
  for (let def: ThemeDef | undefined = layoutById(id); def && !chain.includes(def); def = def.extends ? layoutById(def.extends) : undefined) chain.push(def);
  const pick = <K extends keyof ThemeDef>(key: K): ThemeDef[K] | undefined => chain.find(d => d[key] !== undefined)?.[key];
  const tokens: Record<TokenName, string> = {};
  for (const def of [...chain].reverse()) Object.assign(tokens, def.tokens);
  const own = chain[0]!;
  return {
    id: own.id,
    name: own.name,
    note: own.note,
    fresh: own.fresh ?? false,
    home: pick('home') ?? null,
    groups: pick('groups') ?? 'classic',
    tour: pick('tour') ?? 'classic',
    dots: pick('dots') ?? null,
    compact: pick('compact') ?? false,
    glass: pick('glass') ?? false,
    tone: pick('tone') ?? null,
    tokens,
  };
}

const RESOLVED = new Map(THEME_DEFS.map(d => [d.id, resolveTheme(d.id)]));
/** Çözülmüş tema (önbellekten; ekranlar her karede sorabilir). */
export const themeOf = (layout: string): ResolvedTheme => RESOLVED.get(layout as Layout) ?? RESOLVED.get('zody')!;

export const themeById = (id: string): Theme => THEMES.find(t => t.id === id) ?? THEMES[0]!;
export const surfaceById = (id: string): Surface => SURFACES.find(s => s.id === id) ?? SURFACES[0]!;

/** CSS değişkenleri; ada ve ayarlar penceresi `applyTheme` ile kullanır (saf, testli). Önce temanın token
 *  farkları, sonra kullanıcının seçtiği vurgu ve ada rengi (seçim her temada geçerli); rengi kendinden olan temada
 *  (Piksel) onların yerine `tone`. */
export function themeVars(theme: string, surface: string, layout = 'zody', tone?: string): Record<string, string> {
  const own = themeOf(layout);
  if (own.tone) return { ...own.tokens, ...toneVars(pixelToneById(tone)) };
  const t = themeById(theme);
  const s = surfaceById(surface);
  return {
    ...own.tokens,
    '--accent': t.accent,
    '--accent-soft': t.accentSoft,
    '--accent-2': t.accent2,
    '--on-accent': t.onAccent,
    '--island': s.island,
    '--bg': s.bg,
  };
}

/** Son uygulamada köke yazılan adlar: tema değişince eski temanın farkları silinir, base.css'e dönülür. */
let written = new Set<string>();

export function applyTheme(theme: string, surface: string, layout = 'zody', tone?: string): void {
  const root = document.documentElement;
  const vars = themeVars(theme, surface, layout, tone);
  for (const name of written) if (!(name in vars)) root.style.removeProperty(name);
  for (const [name, value] of Object.entries(vars)) root.style.setProperty(name, value);
  written = new Set(Object.keys(vars));
  const own = themeOf(layout);
  root.dataset.theme = own.id;
  // Zemini açık ya da koyu olan yüzeylerin tonu ada rengine göre ayarlanır (base.css --wl).
  root.dataset.surface = own.tone ? SURFACES[0]!.id : surfaceById(surface).id;
}
