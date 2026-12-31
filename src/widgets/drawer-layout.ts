// Çekmecenin yerleşimi: 368 px genişliğinde, aşağı doğru uzayan bir tuval. Masaüstü düzeninden tamamen ayrıdır
// (ayar `drawerPlaces`). Widget istenen yere konur, ötekiler yer açar; hiçbir kart üst üste binmez ve arada boşluk
// kalmaz (her kart kendi sütununda yukarı yaslanır). Saf, testli (tests/widget-drawer.test.ts).
import type { DrawerKind, WidgetPlace } from '../lib/types';
import { GRID, resize, SIZES, SPEC, type Box, type Grip, type Place, type Screen, type SizeName } from './layout';
import type { WidgetId } from './model';

/** Tuval genişliği: iki küçük kare yan yana (176 + 16 + 176) ya da bir orta/büyük kart. */
export const DRAWER_WIDTH = 368;
const GAP = 16;
/** Bir kartın en çok boyu. */
const MAX_H = 720;
const SCREEN = 'drawer';
const AREA: Screen = { id: SCREEN, x: 0, y: 0, w: DRAWER_WIDTH, h: 20_000, scale: 1, primary: true };

const snap = (n: number) => Math.round(n / GRID) * GRID;
const clamp = (n: number, lo: number, hi: number) => Math.min(Math.max(n, lo), Math.max(lo, hi));

/** Kutuyu tuvale sığdırır; x ve boy ızgarada. */
function fit(id: WidgetId, box: Box): Box {
  const min = SPEC[id].min;
  const w = clamp(snap(box.w), min.w, DRAWER_WIDTH);
  return { x: clamp(snap(box.x), 0, DRAWER_WIDTH - w), y: Math.max(0, box.y), w, h: clamp(snap(box.h), min.h, MAX_H) };
}

const near = (a: Box, b: Box) => a.x < b.x + b.w + GAP && b.x < a.x + a.w + GAP && a.y < b.y + b.h + GAP && b.y < a.y + a.h + GAP;

/** Kutunun üstüne binmeden durabileceği en yukarı yer (daha önce yerleşenlerin altı). */
function top(box: Box, placed: readonly Box[]): number {
  return placed.reduce((y, p) => (box.x < p.x + p.w + GAP && p.x < box.x + box.w + GAP ? Math.max(y, p.y + p.h + GAP) : y), 0);
}

/** Listedeki her widget'ın tuvaldeki yeri. `held`: şu an tutulan widget ve bulunduğu kutu; sırası ortasına göre
 *  belirlenir, ötekiler onun çevresine dizilir. Yeri olmayan widget en az yer kaplayan yere eklenir. */
export function arrange(ids: readonly WidgetId[], saved: readonly WidgetPlace[], held?: { id: WidgetId; box: Box }): Place[] {
  const known: { id: WidgetId; box: Box; rank: number }[] = [];
  const fresh: WidgetId[] = [];
  for (const id of ids) {
    const at = held?.id === id ? held.box : saved.find(p => p.id === id);
    if (!at) {
      fresh.push(id);
      continue;
    }
    const box = fit(id, at);
    // Tutulan kart, üst kenarı bir kartın ortasını geçince onun altına iner.
    known.push({ id, box, rank: held?.id === id ? box.y : held ? box.y + box.h / 2 : box.y });
  }
  known.sort((a, b) => a.rank - b.rank || a.box.x - b.box.x);
  const out = new Map<WidgetId, Place>();
  const put = (id: WidgetId, box: Box) => out.set(id, { id, screen: SCREEN, ...box, y: top(box, [...out.values()]) });
  for (const k of known) put(k.id, k.box);
  for (const id of fresh) {
    const { w, h } = SIZES[SPEC[id].start];
    // En yukarıdaki boş yer (aradaki delik de olur).
    const placed = [...out.values()];
    const spots: Box[] = [];
    for (const y of [0, ...placed.map(p => p.y + p.h + GAP)]) for (let x = 0; x <= DRAWER_WIDTH - w; x += w + GAP) spots.push({ x, y, w, h });
    const free = spots.filter(s => !placed.some(p => near(s, p))).sort((a, b) => a.y - b.y || a.x - b.x)[0]!;
    out.set(id, { id, screen: SCREEN, ...free });
  }
  return ids.map(id => out.get(id)!);
}

/** Tuvalin boyu: en alttaki kartın altı. */
export const heightOf = (places: readonly Box[]): number => places.reduce((h, p) => Math.max(h, p.y + p.h), 0);

/** Çekmecenin açılışı (Rust `widgets.rs` `View`): ölçüler mantıksal px, pencerenin üstüne göre. */
export interface DrawerView {
  /** Açılış sırası; kapanış haberinde geri gönderilir. */
  turn: number;
  /** Ne açılıyor: widget paneli ya da ray. */
  kind: DrawerKind;
  side: 'left' | 'right';
  /** Yalnız bu widget (Kısayollar çentiği); null: bütün çekmece. */
  only: WidgetId | null;
  /** Panelin kenardan uzaklığı. */
  offset: number;
  /** Çentiğin ortası ve boyu. */
  center: number;
  notch: number;
  /** Panelin kalabileceği aralık. */
  top: number;
  bottom: number;
  /** Bu derlemede marka logosu var mı (raydaki "Görünüm" seçeneği). */
  logo: boolean;
}

/** Panelin üst kenarı: çentiğin ortasına hizalı, aralığın dışına taşmaz. */
export const panelTop = (v: Pick<DrawerView, 'center' | 'top' | 'bottom'>, h: number): number => clamp(v.center - h / 2, v.top, v.bottom - h);

/** Tek widget'lık panelde kartın boyu; dar ve alçak bir ekranda aralığa sığar. */
export const soloHeight = (id: WidgetId, v: Pick<DrawerView, 'top' | 'bottom'>): number => Math.min(id === 'todos' ? 330 : 168, v.bottom - v.top - 24);

/** Kenardan çekince yeni kutu; genişlik tuvalde kalır. */
export function stretch(id: WidgetId, start: Box, grip: Grip, dx: number, dy: number): Box {
  return fit(id, resize(id, start, grip, dx, dy, AREA));
}

export function sized(place: Place, size: SizeName): Box {
  return fit(place.id, { ...place, ...SIZES[size] });
}

/** Kaydedilecek liste: görünenler ve şu an listede olmayanların eski yeri (geri eklenince boyu hatırlanır). */
export function keep(saved: readonly WidgetPlace[], shown: readonly Place[]): WidgetPlace[] {
  return [...shown, ...saved.filter(s => !shown.some(p => p.id === s.id))];
}
