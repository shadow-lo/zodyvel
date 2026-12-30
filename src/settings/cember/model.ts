// Çember menü düzenleyicisinin hesabı: listeyi değiştiren işlemler ve sürüklerken imlecin nereye denk geldiği. Saf
// işlevler, testli (tests/cember-ayar.test.ts). Liste hiç yerinde değişmez, bu yüzden geri alma eski listeyi tutmaktır.
import { angle, MAX_ITEMS, MAX_SUB, MIN_ITEMS, R, SUB_HALF, subAngles } from '../../ring/geometry';

/** `auto`: içini Zodyvel'in doldurduğu dilim (Oturumlar, Projeler, İstemler); yalnız ilk halkada durur. */
export type NodeKind = 'action' | 'auto' | 'app' | 'file' | 'folder' | 'web' | 'group';

/** Rust'tan gelen öğe (src-tauri/src/cember/edit.rs). Yol ve adres gelmez, `key` onların yerine geçer. */
export interface Source {
  key: string;
  /** Aynı uygulama, dosya ya da işlevde aynı sayı. */
  same: number;
  kind: NodeKind;
  name: string;
  note: string;
  icon: string;
  color: string;
  drawn: boolean;
  closed: boolean;
  items: Source[] | null;
}

/** Halkadaki öğe. */
export interface Node extends Omit<Source, 'key' | 'items'> {
  id: string;
  /** Yeni kategoride yok. */
  key: string | null;
  /** Ad silinirse dönülen ad. */
  first: string;
  items: Node[] | null;
}

/** Kaydedilen biçim. */
export interface Entry {
  key: string | null;
  name: string;
  icon: string;
  color: string;
  drawn: boolean;
  items: Entry[] | null;
}

/** Öğenin yeri: `parent` kategorinin kimliği, ilk halkada null. */
export interface Spot {
  parent: string | null;
  index: number;
}

export interface Drag {
  item: Node;
  /** Halkadan alındı; değilse yandan ya da bilgisayardan geliyor. */
  own: boolean;
  /** Sürüklenen çıkarılmış liste. */
  base: readonly Node[];
  at: Spot | null;
  /** Üstünde durulan kategori: bırakınca sonuna girer. */
  into: string | null;
  /** Sürükleme başlarken açık olan kategori. */
  open: string | null;
}

let seq = 0;
export const nodeOf = (s: Source): Node => ({ ...s, id: `n${++seq}`, first: s.name, items: s.items?.map(nodeOf) ?? null });
export const newGroup = (name: string, color: string): Node => ({ id: `n${++seq}`, key: null, same: -1 - seq, kind: 'group', name, first: name, note: '', icon: 'brush', color, drawn: false, closed: false, items: [] });
export const entryOf = ({ key, name, icon, color, drawn, items }: Node): Entry => ({ key, name, icon, color, drawn, items: items?.map(entryOf) ?? null });

export interface Found {
  node: Node;
  parent: Node | null;
  index: number;
  row: readonly Node[];
}

export function find(list: readonly Node[], id: string | null): Found | null {
  for (const [index, node] of list.entries()) {
    if (node.id === id) return { node, parent: null, index, row: list };
    const sub = node.items?.findIndex(n => n.id === id) ?? -1;
    if (sub >= 0) return { node: node.items![sub]!, parent: node, index: sub, row: node.items! };
  }
  return null;
}

export const patch = (list: readonly Node[], id: string, change: Partial<Node>): Node[] =>
  list.map(n => (n.id === id ? { ...n, ...change } : n.items ? { ...n, items: patch(n.items, id, change) } : n));

export const without = (list: readonly Node[], id: string): Node[] =>
  list.filter(n => n.id !== id).map(n => (n.items?.some(s => s.id === id) ? { ...n, items: without(n.items, id) } : n));

const put = (row: readonly Node[], node: Node, index: number): Node[] => [...row.slice(0, index), node, ...row.slice(index)];
export const insert = (list: readonly Node[], node: Node, at: Spot): Node[] =>
  at.parent === null ? put(list, node, at.index) : list.map(n => (n.id === at.parent && n.items ? { ...n, items: put(n.items, node, at.index) } : n));

/** Bir ileri ya da geri. İlk halka döner, kategorinin içi dönmez; oynamıyorsa null. */
export function shift(list: readonly Node[], id: string, by: 1 | -1): Node[] | null {
  const f = find(list, id);
  if (!f || f.row.length < 2) return null;
  const to = f.parent ? f.index + by : (f.index + by + f.row.length) % f.row.length;
  if (to < 0 || to >= f.row.length) return null;
  return insert(without(list, id), f.node, { parent: f.parent?.id ?? null, index: to });
}

/** Kategoriye girebilir mi. */
export const fitsInside = (n: Pick<Node, 'kind'>) => n.kind !== 'group' && n.kind !== 'auto';
/** Aynı öğe bu sırada var mı. Hazır kategori, içindekilerin hepsi bir kategoride duruyorsa vardır. */
export const holds = (row: readonly Node[], s: Pick<Source, 'same' | 'items'>): boolean =>
  row.some(n => n.same === s.same || (!!s.items?.length && s.items.every(it => n.items?.some(own => own.same === it.same))));
export const hasRoom = (group: Node) => (group.items?.length ?? 0) < MAX_SUB;

/** Menüde görünecek öğe sayısı: boş kategori sayılmaz. */
export const full = (list: readonly Node[]) => list.filter(n => n.kind !== 'group' || n.items!.length > 0).length;
/** Bu değişiklik halkayı en az sayının altına düşürüyor mu. */
export const tooFew = (from: readonly Node[], to: readonly Node[]) => full(to) < MIN_ITEMS && full(to) < full(from);

/** `id` alınıp sürüklenmeye başladı. */
export function lift(list: readonly Node[], item: Node, own: boolean, open: string | null): Drag {
  const f = own ? find(list, item.id) : null;
  return {
    item,
    own,
    base: f ? without(list, item.id) : list,
    at: f ? { parent: f.parent?.id ?? null, index: f.index } : null,
    into: null,
    open: open === item.id ? null : open,
  };
}

/** Sürüklerken ekranda duran liste: öğe, bırakılacağı yerde. */
export const shown = (drag: Drag): Node[] => (drag.at ? insert(drag.base, drag.item, drag.at) : [...drag.base]);

/** Bırakıldı. Aynı liste dönerse bir şey değişmedi. */
export function dropped(list: readonly Node[], drag: Drag): readonly Node[] {
  const group = drag.into && find(drag.base, drag.into)?.node;
  if (group) return insert(drag.base, drag.item, { parent: group.id, index: group.items!.length });
  if (!drag.at) return drag.own ? drag.base : list;
  const f = drag.own ? find(list, drag.item.id) : null;
  const still = f && f.index === drag.at.index && (f.parent?.id ?? null) === drag.at.parent;
  return still ? list : shown(drag);
}

const TAU = 2 * Math.PI;
/** Bu yarıçaptan sonrası açık kategorinin halkası, `REACH`'ten sonrası boşluk. */
const EDGE = 194;
const REACH = 330;

type Under =
  | { in: 'hub' }
  /** `exact`: tam bir dilimin üstünde; değilse iki uçtaki boşlukta. */
  | { in: 'group'; group: Node; index: number; exact: boolean }
  /** `off`: dilimin ortasından uzaklık, -0.5 ile 0.5 arası. */
  | { in: 'ring'; index: number; off: number };

/** Merkeze göre (x, y) neyin üstünde; halkanın dışındaysa null. */
export function under(x: number, y: number, list: readonly Node[], open: string | null): Under | null {
  const r = Math.hypot(x, y);
  const a = Math.atan2(y, x);
  const parent = list.findIndex(n => n.id === open);
  const group = list[parent];
  if (r > EDGE && r < REACH && group?.items) {
    const m = group.items.length;
    const d = ((((a - angle(parent, list.length) + 3 * Math.PI) % TAU) + TAU) % TAU) - Math.PI;
    const j = Math.round(d / (2 * SUB_HALF) + (m - 1) / 2);
    if (Math.abs(d) <= (m + 1) * SUB_HALF) return { in: 'group', group, index: Math.max(0, Math.min(m - 1, j)), exact: j >= 0 && j < m };
  }
  if (r < R.hub - 4) return { in: 'hub' };
  if (r > R.in + 14) return null;
  return { in: 'ring', ...slot(a, list.length) };
}

function slot(a: number, count: number) {
  const v = (a + Math.PI / 2) / (TAU / count);
  return { index: ((Math.round(v) % count) + count) % count, off: v - Math.round(v) };
}

/** İmleç (x, y)'deyken öğe nereye girer. */
export function aim(drag: Drag, x: number, y: number): Pick<Drag, 'at' | 'into'> {
  const { item, at, into } = drag;
  const list = shown(drag);
  const stay = { at, into };
  const u = under(x, y, list, drag.open);
  if (!u) return { at: null, into: null };
  if (u.in === 'hub') return stay;
  if (u.in === 'group') {
    const inside = u.group.items!.some(n => n.id === item.id);
    if (u.group.kind !== 'group' || !fitsInside(item) || (!inside && !hasRoom(u.group))) return stay;
    return { at: { parent: u.group.id, index: u.index }, into: null };
  }
  const target = list[u.index]!;
  if (target.id === item.id) return { at, into: null };
  const ghost = list.findIndex(n => n.id === item.id);
  if (target.kind === 'group' && fitsInside(item) && hasRoom(target)) {
    // Kategorinin öğeden uzak kenarı sıralar, gerisi içine alır.
    let away = Math.abs(u.off);
    if (ghost >= 0) away = ((u.index - ghost + list.length) % list.length <= list.length / 2 ? 1 : -1) * u.off;
    if (away < 0.3) return { at: ghost >= 0 ? at : null, into: target.id };
  }
  if (drag.base.length >= MAX_ITEMS) return { at: null, into: null };
  return { at: { parent: null, index: ghost >= 0 ? u.index : slot(Math.atan2(y, x), list.length + 1).index }, into: null };
}

export interface Fit {
  x: number;
  y: number;
  scale: number;
}

/** Halkayı sahneye sığdırır; açık kategorinin halkası varsa ona da yer açar. */
export function fit(width: number, height: number, count: number, open: { index: number; count: number } | null): Fit {
  let [x0, x1, y0, y1] = [-198, 198, -198, 198];
  if (open?.count) {
    const angles = subAngles(angle(open.index, count), open.count);
    for (let a = angles[0]! - SUB_HALF; a <= angles.at(-1)! + SUB_HALF + 0.01; a += 0.05) {
      const [x, y] = [Math.cos(a) * 296, Math.sin(a) * 296];
      [x0, x1, y0, y1] = [Math.min(x0, x), Math.max(x1, x), Math.min(y0, y), Math.max(y1, y)];
    }
  }
  const scale = Math.max(0.1, Math.min(0.94, (width - 16) / (x1 - x0), (height - 16) / (y1 - y0)));
  return { x: width / 2 - ((x0 + x1) / 2) * scale, y: height / 2 - ((y0 + y1) / 2) * scale, scale };
}

/** Düzenleyicide seçilebilen simgeler; ilk ikisi satır gösterilir, seçili olan her zaman aralarındadır. */
const ICONS = ['folder', 'file', 'img', 'down', 'code', 'term', 'globe', 'brush', 'pen', 'book', 'music', 'game', 'box', 'spark', 'target', 'moon', 'cup', 'quote', 'find', 'tray', 'pulse', 'gear'];
export const COLORS = ['#ffb65c', '#ffd160', '#93dba6', '#62e0d0', '#6fcfff', '#6ea6ff', '#a99bff', '#cba6ff', '#ff92bd', '#ff86a8', '#ff9580', '#e6b98a', '#c5ccd9', '#86e3ae'];

export function icons(current: string, count: number): string[] {
  const list = ICONS.slice(0, count);
  return list.includes(current) ? list : [current, ...list.slice(0, count - 1)];
}
