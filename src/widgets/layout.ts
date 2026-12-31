// Masaüstü widget'larının yerleşimi: ızgara, boyutlar, boş yer bulma, sürükleme ve boyutlandırma hesabı. Saf (testli);
// ekrana çizim Widgets.svelte'te. Yerler ekranın sol üstüne göre mantıksal pikseldir, ekran ölçeği çizerken uygulanır.
import type { WidgetPlace } from '../lib/types';
import { WIDGET_IDS, type WidgetId } from './model';

/** Rust `widgets_screens`: fiziksel piksel, widget penceresinin sol üstüne göre. */
export interface Screen {
  id: string;
  x: number;
  y: number;
  w: number;
  h: number;
  scale: number;
  primary: boolean;
}

export type Place = WidgetPlace & { id: WidgetId };

/** Bırakınca ve boyutlanınca oturulan ızgara (px). */
export const GRID = 16;
const GAP = 16;
/** Kendiliğinden dizilirken ekran kenarlarından pay (üstte ada, altta görev çubuğu). */
const EDGE = { top: 96, right: 48, bottom: 80, left: 48 };
/** Çok küçük ekranda, en küçük boylar da sığmayınca. */
const TIGHT = { top: 48, right: 16, bottom: 56, left: 16 };

export type SizeName = 's' | 'm' | 'l';
export const SIZES: Record<SizeName, { w: number; h: number; title: string }> = {
  s: { w: 176, h: 176, title: 'Küçük' },
  m: { w: 368, h: 176, title: 'Orta' },
  l: { w: 368, h: 368, title: 'Büyük' },
};

const GAUGE = { start: 's', min: { w: 112, h: 112 } } as const;
/** Widget'ın ilk boyu ve inebileceği en küçük boy. Üst sınır ekranın kendisi. */
export const SPEC: Record<WidgetId, { start: SizeName; min: { w: number; h: number } }> = {
  ai: { start: 'l', min: { w: 144, h: 112 } },
  limit: { start: 's', min: { w: 160, h: 128 } },
  clock: { start: 's', min: { w: 112, h: 96 } },
  todos: { start: 'l', min: { w: 160, h: 128 } },
  music: { start: 'm', min: { w: 160, h: 144 } },
  timer: { start: 's', min: { w: 160, h: 128 } },
  note: { start: 'm', min: { w: 128, h: 96 } },
  system: { start: 'm', min: { w: 144, h: 112 } },
  github: { start: 'm', min: { w: 176, h: 112 } },
  weather: { start: 'm', min: { w: 144, h: 112 } },
  calendar: { start: 'm', min: { w: 144, h: 144 } },
  water: { start: 's', min: { w: 144, h: 128 } },
  gauges: { start: 'm', min: { w: 144, h: 144 } },
  'gauge-cpu': GAUGE,
  'gauge-gpu': GAUGE,
  'gauge-ram': GAUGE,
  'gauge-claude1': GAUGE,
  'gauge-claude2': GAUGE,
  'gauge-codex': GAUGE,
};

export interface Box {
  x: number;
  y: number;
  w: number;
  h: number;
}

const snap = (n: number) => Math.round(n / GRID) * GRID;
const clamp = (n: number, lo: number, hi: number) => Math.min(Math.max(n, lo), Math.max(lo, hi));
/** İki kutu arasında `gap` kadar boşluk yok mu (0: gerçekten üst üste mi). */
const close = (a: Box, b: Box, gap: number) => a.x < b.x + b.w + gap && b.x < a.x + a.w + gap && a.y < b.y + b.h + gap && b.y < a.y + a.h + gap;
export const hits = (a: Box, others: readonly Box[]) => others.some(o => close(a, o, 0));

/** Ekranın mantıksal boyu. */
export const logical = (s: Screen) => ({ w: s.w / s.scale, h: s.h / s.scale });

/** Kutuyu ekrana sığdırır: boy en küçük boy ile ekran arasında, kutunun tamamı ekranda. */
export function fit(id: WidgetId, box: Box, screen: Screen): Box {
  const { w: sw, h: sh } = logical(screen);
  const min = SPEC[id].min;
  const w = clamp(box.w, min.w, sw);
  const h = clamp(box.h, min.h, sh);
  return { x: clamp(box.x, 0, sw - w), y: clamp(box.y, 0, sh - h), w, h };
}

export const primaryOf = (screens: readonly Screen[]): Screen | undefined => screens.find(s => s.primary) ?? screens[0];

type Edges = typeof EDGE;
type Size = { w: number; h: number };

/** Kutunun durabileceği boş yerler. En yakın ya da en kenardaki boş yer hep bir komşunun ya da alanın kenarına
 *  yaslıdır; bu yüzden bütün ızgara değil yalnız o kenarlar (ve istenen yerin kendisi) denenir. */
function spots(size: Size, taken: readonly Box[], screen: Screen, edge: Edges, want?: Box): Box[] {
  const { w: sw, h: sh } = logical(screen);
  const right = Math.floor((sw - edge.right) / GRID) * GRID - size.w;
  const bottom = sh - edge.bottom - size.h;
  const xs = new Set([edge.left, right, ...taken.flatMap(t => [t.x + t.w + GAP, t.x - GAP - size.w])]);
  const ys = new Set([edge.top, bottom, ...taken.flatMap(t => [t.y + t.h + GAP, t.y - GAP - size.h])]);
  if (want) {
    xs.add(clamp(want.x, edge.left, right));
    ys.add(clamp(want.y, edge.top, bottom));
  }
  const out: Box[] = [];
  for (const x of xs) {
    if (x < edge.left || x > right) continue;
    for (const y of ys) {
      const box = { x, y, w: size.w, h: size.h };
      if (y >= edge.top && y <= bottom && !taken.some(t => close(box, t, GAP))) out.push(box);
    }
  }
  return out;
}

/** İstenen yere en yakın boş yer. `edge` verilmezse bütün ekran (kullanıcı kenara kadar taşıyabilir). */
function nearest(want: Box, taken: readonly Box[], screen: Screen, edge: Edges = { top: 0, right: 0, bottom: 0, left: 0 }): Box | null {
  const away = (b: Box) => Math.hypot(b.x - want.x, b.y - want.y);
  return spots(want, taken, screen, edge, want).reduce<Box | null>((best, b) => (best && away(best) <= away(b) ? best : b), null);
}

/** Boş yer: sağ üstten başlayıp aşağı, dolunca bir sütun sola. */
function first(size: Size, taken: readonly Box[], screen: Screen, edge: Edges): Box | null {
  return spots(size, taken, screen, edge).reduce<Box | null>((best, b) => (best && (best.x > b.x || (best.x === b.x && best.y <= b.y)) ? best : b), null);
}

// ───────────────────────── Ekran düzenleri ─────────────────────────
//
// Yerler takılı ekranların düzenine (hangi ekranlar, kaç piksel) göre ayrı ayrı saklanır: çözünürlük değişince ya da
// ikinci ekran çıkınca eski düzenin kaydına dokunulmaz, ekran geri gelince her widget eski yerindedir. Görülmemiş bir
// düzende yerler en uygun eski düzenden taşınır.

/** Ekran düzeninin adı: "\\.\DISPLAY1@1920x1080|…". Rust yalnız saklar (widgets/place.rs `setup`). */
export function setupOf(screens: readonly Screen[]): string {
  return screens
    .map(s => `${s.id}@${Math.round(s.w / s.scale)}x${Math.round(s.h / s.scale)}`)
    .sort()
    .join('|');
}

interface OldScreen {
  id: string;
  w: number;
  h: number;
}
function readSetup(setup: string | undefined): OldScreen[] {
  return (setup ?? '').split('|').flatMap(part => {
    const m = /^(.*)@(\d+)x(\d+)$/.exec(part);
    return m ? [{ id: m[1]!, w: Number(m[2]), h: Number(m[3]) }] : [];
  });
}

/** Eski düzendeki ekran şimdi hangisi: aynı ad; Windows adları değiştirdiyse aynı boydaki; yoksa null. */
function sameScreen(id: string, old: readonly OldScreen[], screens: readonly Screen[]): Screen | null {
  const size = (w: number, h: number) => `${Math.round(w)}x${Math.round(h)}`;
  const now = (s: Screen) => size(logical(s).w, logical(s).h);
  const mine = old.find(o => o.id === id);
  const byName = screens.find(s => s.id === id) ?? null;
  if (!mine) return byName;
  // Boylar birebir aynı ama adlar yer değiştirmiş: boya güvenilir. Aynı boydakiler sırayla eşlenir.
  const renamed = old.map(o => size(o.w, o.h)).sort().join() === screens.map(now).sort().join();
  if (byName && (!renamed || now(byName) === size(mine.w, mine.h))) return byName;
  const alike = (o: OldScreen) => size(o.w, o.h) === size(mine.w, mine.h);
  const free = screens.filter(s => now(s) === size(mine.w, mine.h) && !old.some(o => o.id === s.id && alike(o)));
  return free[old.filter(o => alike(o) && !screens.some(s => s.id === o.id && now(s) === size(o.w, o.h))).findIndex(o => o.id === id)] ?? byName;
}

/** Başka boydaki ekrana taşıma: kutu yakın olduğu kenara uzaklığını korur (sağdaki sağda, alttaki altta kalır). */
function carry(box: Box, from: Size, to: Size): Box {
  const side = (at: number, len: number, a: number, b: number) => (at + len / 2 > a / 2 ? at + b - a : at);
  return { ...box, x: side(box.x, box.w, from.w, to.w), y: side(box.y, box.h, from.h, to.h) };
}

/** Bu düzende yeri olmayan widget'ın yeri hangi kayıttan taşınsın: şimdiki ekranları en çok içeren, eşitse en yeni. */
function source(id: WidgetId, saved: readonly WidgetPlace[], screens: readonly Screen[]): WidgetPlace | undefined {
  const score = (p: WidgetPlace) => {
    // Eski sürümün kaydında düzen yok; ekranı takılıysa geçerli sayılır.
    if (!p.setup) return screens.some(s => s.id === p.screen) ? screens.length : 0;
    const old = readSetup(p.setup);
    return screens.filter(s => old.some(o => o.id === s.id)).length;
  };
  return saved.filter(p => p.id === id).reduce<WidgetPlace | undefined>((best, p) => (best && score(best) >= score(p) ? best : p), undefined);
}

interface Item {
  id: WidgetId;
  screen: Screen;
  /** Durmak istediği yer; yoksa boş yere dizilir. */
  want: Box | null;
  size: Size;
  pinned?: boolean;
  /** Başka boydaki ekrandan taşındı: komşuya bitişik kalmasın, olağan aralık aransın. */
  moved?: boolean;
}

/** Yer kalmayınca inilen boylar: hazır boylar, en sonda en küçük boy. */
function steps(item: Item, floor: 's' | 'min'): Size[] {
  const min = SPEC[item.id].min;
  const under = (['l', 'm', 's'] as const).map(k => SIZES[k]).filter(s => s.w <= item.size.w && s.h <= item.size.h && s.w * s.h < item.size.w * item.size.h);
  const list: Size[] = [item.size, ...under];
  if (floor === 'min') list.push(min);
  return list.map(({ w, h }) => ({ w: Math.max(w, min.w), h: Math.max(h, min.h) }));
}

/** Widget'ları bir ekrana yerleştirir. Hepsi sığana kadar en büyükten başlayarak küçültür; yine sığmayan `left`. */
function pack(items: readonly Item[], fixed: readonly Box[], screen: Screen, floor: 's' | 'min', edge: Edges): { placed: Map<WidgetId, Box>; left: Item[] } {
  const ladder = items.map(i => steps(i, floor));
  const level = items.map(() => 0);
  for (;;) {
    const placed = new Map<WidgetId, Box>();
    const taken = () => [...fixed, ...placed.values()];
    const size = (n: number) => ladder[n]![level[n]!]!;
    const wants = items.flatMap((item, n) => (item.want ? [{ item, box: fit(item.id, { ...item.want, ...size(n) }, screen) }] : []));
    // Önce yeri boş olanlar oturur, sonra çakışanlar en yakın boş yere, en son yeri olmayanlar.
    for (const { item, box } of wants) if (!taken().some(t => close(box, t, item.moved ? GAP : 0))) placed.set(item.id, box);
    for (const { item, box } of wants) {
      const spot = placed.has(item.id) ? null : nearest(box, taken(), screen, edge);
      if (spot) placed.set(item.id, spot);
    }
    items.forEach((item, n) => {
      const spot = item.want ? null : first(size(n), taken(), screen, edge);
      if (spot) placed.set(item.id, spot);
    });
    const left = items.filter(i => !placed.has(i.id));
    if (!left.length) return { placed, left };
    let down = -1;
    const area = (n: number) => size(n).w * size(n).h;
    items.forEach((_, n) => {
      if (level[n]! + 1 < ladder[n]!.length && (down < 0 || area(n) >= area(down))) down = n;
    });
    if (down < 0) return { placed, left };
    level[down]!++;
  }
}

/** Listedeki her widget'ın çizileceği yer; hiçbiri üst üste binmez. Bu ekran düzeninde kullanıcının koyduğu yer olduğu
 *  gibi kalır. Yeri olmayanlar (yeni eklenen, eski sürümden ya da başka düzenden gelen) boş yere konur, sığmazsa
 *  küçülür. En küçük boyda da sığmayan widget sonuçta yoktur (çağıran söyler). Ekran yoksa boş. */
export function resolve(ids: readonly WidgetId[], saved: readonly WidgetPlace[], screens: readonly Screen[]): Place[] {
  const primary = primaryOf(screens);
  if (!primary) return [];
  const setup = setupOf(screens);
  const out = new Map<WidgetId, Place>();
  const on = (s: Screen) => [...out.values()].filter(p => p.screen === s.id);
  const put = (id: WidgetId, s: Screen, box: Box, pinned?: boolean) => out.set(id, { id, screen: s.id, x: box.x, y: box.y, w: box.w, h: box.h, ...(pinned ? { pinned } : {}) });

  const exact = ids.flatMap(id => saved.find(p => p.id === id && p.setup === setup) ?? []);
  let rest: Item[] = [];
  for (const p of [...exact.filter(p => p.pinned), ...exact.filter(p => !p.pinned)]) {
    const id = p.id as WidgetId;
    const screen = screens.find(s => s.id === p.screen) ?? primary;
    const box = fit(id, p, screen);
    if (hits(box, on(screen))) rest.push({ id, screen, want: box, size: box, pinned: p.pinned });
    else put(id, screen, box, p.pinned);
  }
  const carried: (Item & { home: boolean })[] = [];
  const fresh: Item[] = [];
  for (const id of ids) {
    if (exact.some(p => p.id === id)) continue;
    const p = source(id, saved, screens);
    if (!p) {
      fresh.push({ id, screen: primary, want: null, size: SIZES[SPEC[id].start] });
      continue;
    }
    const old = readSetup(p.setup);
    const home = sameScreen(p.screen, old, screens);
    const screen = home ?? primary;
    const from = old.find(o => o.id === p.screen);
    const box = fit(id, from ? carry(p, from, logical(screen)) : p, screen);
    carried.push({ id, screen, want: box, size: { w: box.w, h: box.h }, pinned: p.pinned, home: !!home, moved: !!from && (Math.round(logical(screen).w) !== from.w || Math.round(logical(screen).h) !== from.h) });
  }
  // Sabitlenen önce, sonra kendi ekranında kalan; ekranı çıkmış olan onlara yer açtırmaz.
  carried.sort((a, b) => Number(!!b.pinned) - Number(!!a.pinned) || Number(b.home) - Number(a.home));
  rest = [...rest, ...carried, ...fresh];

  const settle = (items: readonly Item[], floor: 's' | 'min', edge: Edges, elsewhere: boolean): { places: [Item, Screen, Box][]; left: Item[] } => {
    const places: [Item, Screen, Box][] = [];
    let left: Item[] = [];
    const run = (list: readonly Item[], s: Screen) => {
      const r = pack(list, [...on(s), ...places.filter(p => p[1] === s).map(p => p[2])], s, floor, edge);
      for (const i of list) if (r.placed.has(i.id)) places.push([i, s, r.placed.get(i.id)!]);
      return r.left;
    };
    for (const s of screens) left.push(...run(items.filter(i => i.screen === s), s));
    if (elsewhere) for (const s of screens) if (left.length) left = [...left.filter(i => i.screen === s), ...run(left.filter(i => i.screen !== s).map(i => ({ ...i, want: null })), s)];
    return { places, left };
  };
  // Önce okunaklı boyda, sonra öteki ekrana taşarak, en son en küçük boyda ve kenara kadar.
  const tries = [settle(rest, 's', EDGE, true)];
  if (tries[0]!.left.length) tries.push(settle(rest, 'min', EDGE, true));
  if (tries.at(-1)!.left.length) tries.push(settle(rest, 'min', TIGHT, true));
  // Son çare: en küçük boylarıyla, yüksekler önce dizilir (daha sıkı oturur).
  if (tries.at(-1)!.left.length) {
    const small = rest.map(i => ({ ...i, want: null, size: SPEC[i.id].min })).sort((a, b) => b.size.h - a.size.h || b.size.w - a.size.w);
    tries.push(settle(small, 'min', TIGHT, true));
  }
  const best = tries.reduce((a, b) => (b.left.length < a.left.length ? b : a));
  for (const [item, s, box] of best.places) put(item.id, s, box, item.pinned);
  return ids.flatMap(id => out.get(id) ?? []);
}

/** En çok bu kadar ekran düzeni hatırlanır (Rust place.rs MAX_SETUPS ile aynı). */
const MAX_SETUPS = 6;

/** Kaydedilecek liste: görünenlerin hepsi bu ekran düzenine yazılır (biri taşınınca ötekiler kaymasın). Bu düzende
 *  listeden çıkarılmış olanların ve öteki düzenlerin yerleri unutulmaz; en eski düzen düşer. */
export function merge(saved: readonly WidgetPlace[], shown: readonly Place[], screens: readonly Screen[]): WidgetPlace[] {
  const setup = setupOf(screens);
  const mine = saved.filter(s => s.setup === setup && !shown.some(p => p.id === s.id));
  // Düzensiz (eski sürüm) kayıt, ekranı şimdi takılı değilse o ekran için saklanır.
  const others = saved.filter(s => s.setup !== setup && (s.setup || !shown.some(p => p.id === s.id) || !screens.some(n => n.id === s.screen)));
  const keep = [setup, ...new Set(others.map(s => s.setup ?? ''))].slice(0, MAX_SETUPS);
  return [...shown.map(p => ({ ...p, setup })), ...mine, ...others.filter(s => keep.includes(s.setup ?? ''))];
}

/** Yerin penceredeki CSS kutusu. `dpr`: pencerenin kendi ölçeği (devicePixelRatio). */
export function toCss(place: Box, screen: Screen, dpr: number): Box {
  const k = screen.scale / dpr;
  return { x: screen.x / dpr + place.x * k, y: screen.y / dpr + place.y * k, w: place.w * k, h: place.h * k };
}

/** Hizalama çizgisi (mantıksal px, ekranın sol üstüne göre): `at` çizginin yeri, `from`-`to` uzandığı aralık. */
export interface Guide {
  axis: 'x' | 'y';
  at: number;
  from: number;
  to: number;
}
/** Bu kadar yaklaşınca komşunun hizasına oturur. */
const MAGNET = 7;

/** Kutuyu komşuların kenar ve orta hizasına (ve ekranın ortasına) oturtur; hiza yoksa ızgaraya. */
function align(box: Box, others: readonly Box[], screen: Screen, magnet: number): { box: Box; guides: Guide[] } {
  const area = { x: 0, y: 0, ...logical(screen) };
  const one = (axis: 'x' | 'y') => {
    const len = axis === 'x' ? 'w' : 'h';
    const size = box[len];
    // `at`: kutunun başlangıcı; `line`: çizilecek çizgi (komşuya bitişmede çizgi yok).
    const marks: { at: number; line?: number; by: Box }[] = [{ at: (area[len] - size) / 2, line: area[len] / 2, by: area }];
    for (const o of others) {
      const end = o[axis] + o[len];
      marks.push({ at: o[axis], line: o[axis], by: o }, { at: end - size, line: end, by: o }, { at: o[axis] + (o[len] - size) / 2, line: o[axis] + o[len] / 2, by: o });
      marks.push({ at: end + GAP, by: o }, { at: o[axis] - GAP - size, by: o });
    }
    const off = (m: { at: number }) => Math.abs(m.at - box[axis]);
    const best = marks.filter(m => off(m) <= magnet && m.at >= 0 && m.at + size <= area[len]).sort((a, b) => off(a) - off(b))[0];
    return { at: best ? best.at : snap(box[axis]), marks };
  };
  const x = one('x');
  const y = one('y');
  const at = { ...box, x: x.at, y: y.at };
  const guides = (axis: 'x' | 'y', { marks }: ReturnType<typeof one>): Guide[] => {
    const [cross, len] = axis === 'x' ? (['y', 'h'] as const) : (['x', 'w'] as const);
    const out = new Map<number, Guide>();
    for (const m of marks) {
      if (m.line === undefined || Math.abs(m.at - at[axis]) > 0.5) continue;
      const old = out.get(m.line);
      const from = Math.min(at[cross], m.by[cross], old?.from ?? Infinity);
      const to = Math.max(at[cross] + at[len], m.by[cross] + m.by[len], old?.to ?? 0);
      out.set(m.line, { axis, at: m.line, from, to });
    }
    return [...out.values()];
  };
  return { box: at, guides: [...guides('x', x), ...guides('y', y)] };
}

export interface Landing {
  /** Bırakılınca oturacağı yer. */
  place: Place;
  /** Farenin altındaki yer dolu: `place` en yakın boş yer. */
  blocked: boolean;
  guides: Guide[];
}

/** Sürüklenen kutu (CSS px, ekranlar arasında olabilir) bırakılınca hangi ekranda, nereye oturur: kutunun ortasının
 *  bulunduğu, yoksa en yakın ekran. Mantıksal boyut korunur. Yer doluysa en yakın boş yer; ekranda hiç yer yoksa null.
 *  `magnet`: hizaya oturma mesafesi (mantıksal px); Ayarlar'daki küçük modelde fare payı kadar büyür. */
export function land(id: WidgetId, css: Box, size: Size, places: readonly Place[], screens: readonly Screen[], dpr: number, magnet = MAGNET): Landing | null {
  const cx = (css.x + css.w / 2) * dpr;
  const cy = (css.y + css.h / 2) * dpr;
  const away = (s: Screen) => Math.hypot(Math.max(s.x - cx, 0, cx - s.x - s.w), Math.max(s.y - cy, 0, cy - s.y - s.h));
  const screen = [...screens].sort((a, b) => away(a) - away(b))[0];
  if (!screen) return null;
  const others = places.filter(p => p.id !== id && p.screen === screen.id);
  const raw = fit(id, { x: (css.x * dpr - screen.x) / screen.scale, y: (css.y * dpr - screen.y) / screen.scale, w: size.w, h: size.h }, screen);
  const lined = align(raw, others, screen, magnet);
  const box = fit(id, lined.box, screen);
  const at = (b: Box): Place => ({ id, screen: screen.id, x: b.x, y: b.y, w: b.w, h: b.h });
  if (!hits(box, others)) return { place: at(box), blocked: false, guides: lined.guides };
  const spot = nearest(box, others, screen);
  return spot && { place: at(spot), blocked: true, guides: [] };
}

export type Dir = 'left' | 'right' | 'up' | 'down';

/** Klavyeyle taşıma: o yönde `steps` ızgara adımı. Orası doluysa önce daha yakın, sonra komşunun ötesindeki ilk boş yer;
 *  ekranın sonunda o yandaki ekrana geçer. Gidecek yer yoksa null. */
export function nudge(place: Place, dir: Dir, places: readonly Place[], screens: readonly Screen[], steps = 1): Place | null {
  const screen = screens.find(s => s.id === place.screen);
  if (!screen) return null;
  const [axis, len] = dir === 'left' || dir === 'right' ? (['x', 'w'] as const) : (['y', 'h'] as const);
  const sign = dir === 'right' || dir === 'down' ? 1 : -1;
  const others = places.filter(p => p.id !== place.id && p.screen === place.screen);
  const max = Math.max(0, logical(screen)[len] - place[len]);
  const line = (sign > 0 ? Math.floor : Math.ceil)(place[axis] / GRID) * GRID;
  const count = Math.ceil(max / GRID) + 1;
  const order = [...Array.from({ length: steps }, (_, n) => steps - n), ...Array.from({ length: count }, (_, n) => steps + 1 + n)];
  for (const n of order) {
    const at = clamp(line + sign * n * GRID, 0, max);
    const box = { ...place, [axis]: at };
    if (Math.abs(at - place[axis]) > 0.5 && !hits(box, others)) return box;
  }
  // Ekran bitti: o yana bitişik ekran, aynı hizadan girilir.
  const [cross, side] = axis === 'x' ? (['y', 'h'] as const) : (['x', 'w'] as const);
  const gap = (s: Screen) => (sign > 0 ? s[axis] - screen[axis] - screen[len] : screen[axis] - s[axis] - s[len]);
  const next = screens
    .filter(s => s !== screen && gap(s) >= -1 && s[cross] < screen[cross] + screen[side] && screen[cross] < s[cross] + s[side])
    .sort((a, b) => gap(a) - gap(b))[0];
  if (!next) return null;
  const from = toCss(place, screen, 1);
  const [w, h] = [place.w * next.scale, place.h * next.scale];
  const near = clamp(from[cross], next[cross], next[cross] + next[side] - (side === 'h' ? h : w));
  const edge = sign > 0 ? next[axis] : next[axis] + next[len] - (len === 'w' ? w : h);
  return land(place.id, { ...(axis === 'x' ? { x: edge, y: near } : { x: near, y: edge }), w, h }, place, places, screens, 1)?.place ?? null;
}

/** Widget'ı başka ekrana, aynı yerine taşır; yer doluysa en yakın boş yere, hiç yoksa null. */
export function toScreen(place: Place, screen: Screen, places: readonly Place[], screens: readonly Screen[]): Place | null {
  return land(place.id, toCss(fit(place.id, place, screen), screen, 1), place, places, screens, 1)?.place ?? null;
}

/** Tutulan kenarlar: 'n' üst, 's' alt, 'w' sol, 'e' sağ; köşede ikisi birden ("se"). */
export type Grip = 'n' | 's' | 'e' | 'w' | 'ne' | 'nw' | 'se' | 'sw';

/** Kenardan çekince yeni kutu (dx/dy mantıksal px). Karşı kenar yerinde kalır; tutulan kenar ızgaraya oturur ve
 *  komşu widget'a (`others`) gelince durur. */
export function resize(id: WidgetId, start: Box, grip: Grip, dx: number, dy: number, screen: Screen, others: readonly Box[] = []): Box {
  const { w: sw, h: sh } = logical(screen);
  const min = SPEC[id].min;
  let { x, y } = start;
  let right = x + start.w;
  let bottom = y + start.h;
  if (grip.includes('e')) right = clamp(snap(right + dx), x + min.w, sw);
  if (grip.includes('s')) bottom = clamp(snap(bottom + dy), y + min.h, sh);
  if (grip.includes('w')) x = clamp(snap(x + dx), 0, right - min.w);
  if (grip.includes('n')) y = clamp(snap(y + dy), 0, bottom - min.h);
  return stop({ x, y, w: right - x, h: bottom - y }, start, others);
}

/** Büyüyen kutuyu komşularda durdurur. Köşeden çekerken iki yön de mümkünse daha büyük kalan seçilir. */
function stop(box: Box, start: Box, others: readonly Box[]): Box {
  for (const o of others) {
    if (!close(box, o, GAP)) continue;
    const cut: Box[] = [];
    const add = (x: number, y: number, r: number, b: number) => cut.push({ x, y, w: r - x, h: b - y });
    const [r, b, r0, b0] = [box.x + box.w, box.y + box.h, start.x + start.w, start.y + start.h];
    if (r > r0 && o.x >= r0) add(box.x, box.y, Math.min(r, Math.max(r0, o.x - GAP)), b);
    if (b > b0 && o.y >= b0) add(box.x, box.y, r, Math.min(b, Math.max(b0, o.y - GAP)));
    if (box.x < start.x && o.x + o.w <= start.x) add(Math.max(box.x, Math.min(start.x, o.x + o.w + GAP)), box.y, r, b);
    if (box.y < start.y && o.y + o.h <= start.y) add(box.x, Math.max(box.y, Math.min(start.y, o.y + o.h + GAP)), r, b);
    if (cut.length) box = cut.reduce((a, c) => (c.w * c.h > a.w * a.h ? c : a));
  }
  return box;
}

/** Hazır boya geçiş: sol üst köşe kalır, taşarsa içeri kayar; yer doluysa en yakın boş yere geçer, yoksa null. */
export function withSize(place: Place, size: SizeName, screen: Screen, places: readonly Place[] = []): Place | null {
  const { w, h } = SIZES[size];
  const others = places.filter(p => p.id !== place.id && p.screen === place.screen);
  const box = fit(place.id, { x: place.x, y: place.y, w, h }, screen);
  const spot = hits(box, others) ? nearest(box, others, screen) : box;
  return spot && { ...place, x: spot.x, y: spot.y, w: spot.w, h: spot.h };
}

export function sizeName(place: Box): SizeName | null {
  return (Object.keys(SIZES) as SizeName[]).find(k => SIZES[k].w === place.w && SIZES[k].h === place.h) ?? null;
}

export const isWidget = (id: string): id is WidgetId => (WIDGET_IDS as readonly string[]).includes(id);
