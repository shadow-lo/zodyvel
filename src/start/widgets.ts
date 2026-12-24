// Başlat menüsünün karo alanı (design/baslat-menusu/baslat-widget.html, B Karo): hangi widget nerede ve hangi boyda.
// Saf hesap, testli (tests/start-widgets.test.ts); kayıt Rust start/tiles.rs, düzenleme board.svelte.ts.
// Yalnız sıra ve boy saklanır. Yeri CSS bulur (`grid-auto-flow: row dense`); `place` aynı yeri hesaplar.
import type { StartTile, StartWidgets } from '../lib/types';
import type { Feeds } from './model';
import type { StartView } from './view';

export type Tile = StartTile;
export type WidgetId = Tile['id'];
export type Size = Tile['size'];
export type ZoneId = 'island' | 'left' | 'right';
/** Görünümün alanları ve karoları. */
export type Zones = Partial<Record<ZoneId, Tile[]>>;
type Look = StartView['look'];

export const SIZES: readonly Size[] = ['S', 'M', 'L'];
/** Boyun tuttuğu sütun ve satır. */
export const SPAN: Record<Size, readonly [number, number]> = { S: [1, 1], M: [2, 1], L: [2, 2] };
export const GRID: Record<ZoneId, { cols: number; rows: number }> = {
  island: { cols: 6, rows: 2 },
  left: { cols: 2, rows: 3 },
  right: { cols: 2, rows: 3 },
};
export const zonesOf = (look: Look): readonly ZoneId[] => (look === 'band' ? ['left', 'right'] : ['island']);

/** Widget'lar; `feed`: verisinin geldiği modül, kapalıysa widget yok. Rust start/tiles.rs KNOWN ile aynı. */
export const WIDGETS: readonly { id: WidgetId; name: string; feed?: keyof Feeds }[] = [
  { id: 'sessions', name: 'Oturumlar', feed: 'ai' },
  { id: 'limit', name: 'Kalan hak', feed: 'limits' },
  { id: 'usage', name: 'Bugünkü iş', feed: 'usage' },
  { id: 'changes', name: 'Değişiklikler', feed: 'git' },
  { id: 'calendar', name: 'Takvim', feed: 'plans' },
  { id: 'todos', name: 'Yapılacaklar', feed: 'todos' },
  { id: 'timer', name: 'Sayaç', feed: 'timer' },
  { id: 'music', name: 'Müzik', feed: 'music' },
  { id: 'weather', name: 'Hava', feed: 'weather' },
  { id: 'system', name: 'Bilgisayar', feed: 'system' },
  { id: 'note', name: 'Not' },
  { id: 'clock', name: 'Saat' },
];
export const nameOf = (id: WidgetId): string => WIDGETS.find(w => w.id === id)!.name;

/** Widget'ın modülü açık mı. */
export function usable(id: WidgetId, on: Feeds): boolean {
  const feed = WIDGETS.find(w => w.id === id)?.feed;
  return !feed || on[feed];
}

/** Menü açıkken istenecek veri: modülü açık olsa da alana eklenmemiş widget'ınki istenmez. Oturumları Projeler sekmesi
 *  ve arama da kullanır; hava takvim kartında da yazar. */
export function neededFeeds(on: Feeds, ids: readonly WidgetId[]): Feeds {
  const has = (id: WidgetId) => ids.includes(id);
  return {
    ai: on.ai,
    plans: on.plans && has('calendar'),
    todos: on.todos && has('todos'),
    music: on.music && has('music'),
    weather: on.weather && (has('weather') || has('calendar')),
    limits: on.limits && has('limit'),
    usage: on.usage && has('usage'),
    git: on.git && has('changes'),
    timer: on.timer && has('timer'),
    system: on.system && has('system'),
  };
}

// ───────────────────────────── sığma ─────────────────────────────

export interface Spot {
  col: number;
  row: number;
}

/** Karoların yeri; CSS'in "row dense" kuralı: her karo sırayla, soldan sağa ve yukarıdan aşağı ilk boş yere. Sığmazsa null. */
export function place(zone: ZoneId, tiles: readonly Tile[]): Spot[] | null {
  const { cols, rows } = GRID[zone];
  const full = new Set<number>();
  const out: Spot[] = [];
  for (const { size } of tiles) {
    const [w, h] = SPAN[size];
    const cells = (col: number, row: number) => Array.from({ length: w * h }, (_, i) => (row + Math.floor(i / w)) * cols + col + (i % w));
    let spot: Spot | undefined;
    for (let row = 0; row + h <= rows && !spot; row++) {
      for (let col = 0; col + w <= cols && !spot; col++) if (cells(col, row).every(c => !full.has(c))) spot = { col, row };
    }
    if (!spot) return null;
    cells(spot.col, spot.row).forEach(c => full.add(c));
    out.push(spot);
  }
  return out;
}

export const fits = (zone: ZoneId, tiles: readonly Tile[]): boolean => place(zone, tiles) !== null;

/** Boş hücre sayısı. */
export function free(zone: ZoneId, tiles: readonly Tile[]): number {
  return GRID[zone].cols * GRID[zone].rows - tiles.reduce((sum, t) => sum + SPAN[t.size][0] * SPAN[t.size][1], 0);
}

/** Boy ve ondan küçükleri, büyükten küçüğe. */
const downFrom = (size: Size): Size[] => SIZES.slice(0, SIZES.indexOf(size) + 1).reverse();

/** Sığanlar: önce kendi boyu, sığmazsa küçüğü denenir; hiç sığmayan görünmez (kaydı durur). */
function squeeze(zone: ZoneId, tiles: readonly Tile[]): Tile[] {
  const out: Tile[] = [];
  for (const t of tiles) {
    const size = downFrom(t.size).find(s => fits(zone, [...out, { id: t.id, size: s }]));
    if (size) out.push({ id: t.id, size });
  }
  return out;
}

// ───────────────────────────── varsayılan ve görünen ─────────────────────────────

const t = (id: WidgetId, size: Size): Tile => ({ id, size });

/** Hiç düzenlenmemiş alan. Kalan hak kapalıysa yerini Hava alır; Alttan adada kapalı modülün ilk yerini Saat alır. */
export function defaults(zone: ZoneId, on: Feeds): Tile[] {
  if (zone === 'left') return [t('clock', 'M'), t('calendar', 'L')].filter(x => usable(x.id, on));
  const small = t(on.limits ? 'limit' : 'weather', 'S');
  if (zone === 'right') return [t('music', 'L'), small, t('todos', usable(small.id, on) ? 'S' : 'M')].filter(x => usable(x.id, on));
  const list = [t('sessions', 'L'), t('calendar', 'L'), small, t('todos', 'S'), t('music', 'M')];
  const gap = list.findIndex(x => !usable(x.id, on));
  if (gap >= 0) list[gap] = t('clock', list[gap]!.size);
  return list.filter(x => usable(x.id, on));
}

/** Görünümün çizilecek karoları: kapalı modülünkiler yok, yer hesabına da katılmaz. */
export function visible(saved: StartWidgets | undefined, look: Look, on: Feeds): Zones {
  return Object.fromEntries(zonesOf(look).map(z => [z, squeeze(z, saved?.[z]?.filter(x => usable(x.id, on)) ?? defaults(z, on))]));
}

/** Yeni yerleşimin kaydı: kapalı modülün widget'ı eski sırasında kalır. */
export function merge(saved: StartWidgets | undefined, next: Zones, on: Feeds): StartWidgets {
  const out: StartWidgets = { island: saved?.island ?? null, left: saved?.left ?? null, right: saved?.right ?? null, hidden: saved?.hidden ?? false };
  for (const [zone, tiles] of Object.entries(next) as [ZoneId, Tile[]][]) {
    const list = [...tiles];
    out[zone]?.forEach((x, i) => {
      if (!usable(x.id, on)) list.splice(Math.min(i, list.length), 0, x);
    });
    out[zone] = list;
  }
  return out;
}

// ───────────────────────────── düzenleme ─────────────────────────────

export const zoneOf = (zones: Zones, id: WidgetId): ZoneId | undefined => (Object.keys(zones) as ZoneId[]).find(z => zones[z]!.some(x => x.id === id));
export const tileOf = (zones: Zones, id: WidgetId): Tile | undefined => zones[zoneOf(zones, id) ?? 'island']?.find(x => x.id === id);

export function remove(zones: Zones, id: WidgetId): Zones {
  return Object.fromEntries(Object.entries(zones).map(([z, list]) => [z, list.filter(x => x.id !== id)]));
}

/** Boyu değiştirir; sığmıyorsa null. */
export function resize(zones: Zones, id: WidgetId, size: Size): Zones | null {
  const zone = zoneOf(zones, id);
  if (!zone) return null;
  const list = zones[zone]!.map(x => (x.id === id ? { id, size } : x));
  return fits(zone, list) ? { ...zones, [zone]: list } : null;
}

/** Karoyu `zone` alanında `at` sırasına koyar (başka yerdeyse oradan alır); `sizes` sırayla denenir. Sığmazsa null. */
export function put(zones: Zones, id: WidgetId, zone: ZoneId, at: number, sizes: readonly Size[]): Zones | null {
  const rest = remove(zones, id);
  for (const size of sizes) {
    const list = [...rest[zone]!];
    list.splice(Math.max(0, Math.min(at, list.length)), 0, { id, size });
    if (fits(zone, list)) return { ...rest, [zone]: list };
  }
  return null;
}

/** Listeden ekleme: en boş alanın sonuna, yer varsa orta boy, yoksa küçük. */
export function add(zones: Zones, id: WidgetId): Zones | null {
  const order = (Object.keys(zones) as ZoneId[]).sort((a, b) => free(b, zones[b]!) - free(a, zones[a]!));
  for (const size of ['M', 'S'] as const) {
    for (const zone of order) {
      const next = put(zones, id, zone, Infinity, [size]);
      if (next) return next;
    }
  }
  return null;
}

/** Sürüklerken denenecek boylar: kendi alanında küçülmez, başka alana geçerken sığana kadar küçülür. `size`: ilk boyu. */
export function dragSizes(zones: Zones, id: WidgetId, zone: ZoneId, size: Size): Size[] {
  const now = tileOf(zones, id);
  return now && zoneOf(zones, id) === zone ? [size, now.size] : downFrom(size);
}

const look = (zones: Zones) => JSON.stringify((Object.keys(zones) as ZoneId[]).map(z => [z, zones[z]!.map((x, i) => [x.id, place(z, zones[z]!)?.[i]]).sort()]));

/** Klavyeyle taşıma: o yönde yeri gerçekten değiştiren ilk sıra; Bantta uçtan öbür kenara geçer. Yoksa null. */
export function nudge(zones: Zones, id: WidgetId, dir: 1 | -1): Zones | null {
  const zone = zoneOf(zones, id);
  if (!zone) return null;
  const list = zones[zone]!;
  const { size } = tileOf(zones, id)!;
  for (let at = list.findIndex(x => x.id === id) + dir; at >= 0 && at < list.length; at += dir) {
    const next = put(zones, id, zone, at, [size]);
    if (next && look(next) !== look(zones)) return next;
  }
  const keys = Object.keys(zones) as ZoneId[];
  const other = keys[keys.indexOf(zone) + dir];
  return other ? put(zones, id, other, dir > 0 ? 0 : Infinity, downFrom(size)) : null;
}

export interface Rect {
  left: number;
  top: number;
  width: number;
  height: number;
}

/** İmlecin denk geldiği sıra: bir karonun ilk yarısındaysa onun önü. `rects` sıradaki öbür karolar. */
export function dropAt(rects: readonly Rect[], at: { x: number; y: number }): number {
  const i = rects.findIndex(r => at.y < r.top || (at.y < r.top + r.height && at.x < r.left + r.width / 2));
  return i < 0 ? rects.length : i;
}

/** Köşe tutamağının istediği boy: çekilen en ve boy, hücre ölçüsüyle karşılaştırılır. */
export function gripSize(w: number, h: number, cell: { w: number; h: number }): Size {
  return h > cell.h * 1.5 ? 'L' : w > cell.w * 1.5 ? 'M' : 'S';
}
