// Dock widget'ları: hangileri seçilebilir, hangi biçimde çizilir, hangileri sığar. Saf, testli (tests/dock-tiles.test.ts).
// Kimlikler ve biçimler Rust `dock::TILES` ile aynı. Veri masaüstü widget'larıyla ortak akıştan gelir
// (src/widgets/streams.svelte.ts); çizim DockTile.svelte, içerik kararları tile-view.ts.

export const TILE_IDS = ['ai', 'music', 'weather', 'water', 'system', 'todos', 'timer', 'github', 'calendar'] as const;
export type TileId = (typeof TILE_IDS)[number];

/** [büyük boydaki, küçük boydaki] genişlik (CSS px). */
type Width = readonly [number, number];
interface TileInfo {
  name: string;
  /** Gösterebildikleri; ilki varsayılan, her widget'ta en dar olan `mini` vardır. */
  forms: Readonly<Record<string, { name: string; w: Width }>>;
  /** "Yalnız gerekince" seçeneğinin adı; yoksa seçenek çıkmaz. */
  need?: string;
  /** Tıklayınca ada açmak yerine yapılabilen iş; yoksa seçenek çıkmaz. */
  act?: string;
}

const MINI: Width = [54, 36];
export const TILES: Readonly<Record<TileId, TileInfo>> = {
  ai: {
    name: 'Zody',
    forms: { durum: { name: 'Oturumlar', w: [172, 142] }, limit: { name: 'Kalan hak', w: [156, 136] }, mini: { name: 'Yalnız yüz', w: MINI } },
    need: 'İş varken',
    act: 'Oturuma git',
  },
  music: {
    name: 'Müzik',
    forms: { ad: { name: 'Şarkı adı', w: [214, 154] }, dugme: { name: 'Düğmeler', w: [174, 134] }, mini: { name: 'Yalnız kapak', w: MINI } },
    need: 'Çalarken',
    act: 'Oynat, duraklat',
  },
  weather: {
    name: 'Hava',
    forms: { simdi: { name: 'Şimdi', w: [120, 62] }, saat: { name: 'Saatlik', w: [164, 160] }, mini: { name: 'Yalnız derece', w: MINI } },
  },
  water: {
    name: 'Su',
    forms: { sayi: { name: 'Sayı', w: [100, 78] }, bardak: { name: 'Bardaklar', w: [150, 114] }, mini: { name: 'Yalnız sayı', w: [62, 44] } },
    need: 'Hedef dolana dek',
    act: 'Bardak ekle',
  },
  system: {
    name: 'Sistem',
    forms: { halka: { name: 'Halkalar', w: [138, 82] }, cubuk: { name: 'Çubuklar', w: [146, 138] }, grafik: { name: 'Son bir dakika', w: [172, 124] }, mini: { name: 'Yalnız halka', w: MINI } },
    need: 'Yük yüksekken',
    act: 'Görev Yöneticisi',
  },
  todos: {
    name: 'Yapılacaklar',
    forms: { sayi: { name: 'Kalan iş', w: [116, 58] }, sira: { name: 'Sıradaki iş', w: [184, 150] }, mini: { name: 'Yalnız sayı', w: MINI } },
    need: 'İş kalınca',
    act: 'Sıradakini bitir',
  },
  timer: {
    name: 'Sayaç',
    forms: { sure: { name: 'Süre', w: [128, 88] }, halka: { name: 'Halka ve süre', w: [134, 100] }, mini: { name: 'Yalnız halka', w: MINI } },
    need: 'Çalışırken',
    act: 'Başlat, duraklat',
  },
  github: {
    name: 'GitHub',
    forms: { ozet: { name: 'Özet', w: [184, 140] }, sayi: { name: 'Sayılar', w: [124, 112] }, mini: { name: 'Yalnız simge', w: MINI } },
    need: 'Haber varken',
  },
  calendar: {
    name: 'Ajanda',
    forms: { sira: { name: 'Sıradaki plan', w: [206, 166] }, mini: { name: 'Yalnız gün', w: MINI } },
    need: 'Bir saat kala',
    act: 'Takvimi aç',
  },
};

/** Bir widget'ın kullanıcı ayarı (dock.json `looks`). */
export interface TileLook {
  form: string;
  /** Yalnız gerekince görünsün (tile-view.ts `needed`). */
  need: boolean;
  /** Tıklayınca ada yerine kendi işini yapsın. */
  act: boolean;
}
export type Looks = Partial<Record<TileId, TileLook>>;

export const firstForm = (id: TileId): string => Object.keys(TILES[id].forms)[0]!;
/** Hiç ayarlanmamış widget: ilk biçim, hep görünür, adayı açar. Suda eskiden beri tıklamak bardak ekler. */
export const defaultLook = (id: TileId): TileLook => ({ form: firstForm(id), need: false, act: id === 'water' });

/** Kayıttaki ayar + varsayılan; bilinmeyen biçim ilkine döner, o widget'ta olmayan seçenek kapalı sayılır. */
export function lookOf(looks: Looks, id: TileId): TileLook {
  const base = defaultLook(id);
  const own = looks[id];
  if (!own) return base;
  return { form: TILES[id].forms[own.form] ? own.form : base.form, need: own.need && !!TILES[id].need, act: own.act && !!TILES[id].act };
}

export const formW = (id: TileId, form: string, small: boolean): number => (TILES[id].forms[form] ?? TILES[id].forms.mini!).w[small ? 1 : 0];

/** Hazır düzenler: listeyi ve biçimleri değiştirir, "ne zaman" ve "tıklayınca" seçimlerine dokunmaz. */
export const PRESETS: Readonly<Record<string, readonly (readonly [TileId, string])[]>> = {
  Kodlama: [['ai', 'durum'], ['github', 'sayi'], ['system', 'grafik'], ['timer', 'sure'], ['todos', 'sayi']],
  Günlük: [['calendar', 'sira'], ['weather', 'simdi'], ['todos', 'sayi'], ['water', 'sayi'], ['music', 'dugme']],
  Sade: [['ai', 'mini'], ['weather', 'mini'], ['music', 'mini']],
};
export function applyPreset(name: string, looks: Looks): { widgets: TileId[]; looks: Looks } {
  const rows = PRESETS[name] ?? [];
  const next: Looks = { ...looks };
  for (const [id, form] of rows) next[id] = { ...lookOf(looks, id), form };
  return { widgets: rows.map(([id]) => id), looks: next };
}

/** Karolar arası boşluk (büyük boydaki; küçükte 4). */
export const TILE_GAP = 7;
export const SMALL_GAP = 4;

/** Bilinen ve tekrarsız kimlikler, seçildiği sırayla. */
export function cleanTiles(ids: readonly string[] | undefined): TileId[] {
  return [...new Set(ids ?? [])].filter((id): id is TileId => (TILE_IDS as readonly string[]).includes(id));
}

/** Listede bir adım sola (-1) ya da sağa (1); kenarda değişmez. */
export function shiftTile(ids: readonly TileId[], id: TileId, by: -1 | 1): TileId[] {
  const next = [...ids];
  const at = next.indexOf(id);
  const to = at + by;
  if (at < 0 || to < 0 || to >= next.length) return next;
  [next[at], next[to]] = [next[to]!, next[at]!];
  return next;
}

/** Sürükleyip bırakınca yeni sıra: `x` bırakılan karonun ortası, `centers` çizilen karoların ortaları. Çizilmeyen
 *  (sığmayan ya da modülü kapalı) karolar yerinde kalır. */
export function reorder(all: readonly TileId[], shown: readonly TileId[], id: TileId, x: number, centers: Partial<Record<TileId, number>>): TileId[] {
  const others = shown.filter(t => t !== id);
  const at = others.filter(t => (centers[t] ?? 0) < x).length;
  const next = [...others.slice(0, at), id, ...others.slice(at)];
  return all.map(t => (shown.includes(t) ? next.shift()! : t));
}

/** Dock'taki yerleşim: yer azalınca karolar önce `mini`ye iner, ancak o da yetmezse gizlenir (sığmayan atlanır, daha
 *  dar olan bir sonraki denenir). Kalan yer soldan sağa dağıtılır; ilk sıradakiler seçilen biçimini korur. */
export function layoutTiles(ids: readonly TileId[], room: number, looks: Looks = {}, small = false): { id: TileId; form: string }[] {
  const gap = small ? SMALL_GAP : TILE_GAP;
  let left = room;
  const kept = ids.filter(id => {
    const need = formW(id, 'mini', small) + gap;
    if (need > left) return false;
    left -= need;
    return true;
  });
  return kept.map(id => {
    const { form } = lookOf(looks, id);
    const more = formW(id, form, small) - formW(id, 'mini', small);
    if (more > left) return { id, form: 'mini' };
    left -= more;
    return { id, form };
  });
}
