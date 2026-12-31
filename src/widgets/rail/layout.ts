// Rayın yerleşimi: halkalar, kart, dişli ve panel nerede durur, pencerenin neresi görünür, fare neyin üstünde. Ölçüler
// mantıksal px; `d` ekran kenarından uzaklık, `y` pencerenin üstünden. Saf, testli.
import type { DrawerView } from '../drawer-layout';

export type Side = DrawerView['side'];
export const RAIL = 64;
/** Bir halkanın yeri: boyu, halkanın üst payı ve altındaki yazıya uzaklığı. */
export interface Cell {
  h: number;
  top: number;
  gap: number;
}
/** Rayın üstünde ve altında, halkalardan önce kalan boşluk. */
export const PAD = 10;
export const CARD = { w: 200, h: 96 } as const;
/** Kapalı çıkıntının gövdesi; omuzlarıyla 60 px. */
export const NUB = { w: 14, h: 44, r: 7, q: 8 } as const;
export const NUB_HEIGHT = NUB.h + 2 * NUB.q;
export const PANEL_W = 300;
/** Dişlinin ortası gövdeden bu kadar uzakta, yarıçapı 20 px. */
const GEAR_AT = 28;
const GEAR_R = 20;
/** Omuz ve kart bağlantısı gövdenin bu kadar dışına taşar. */
const FLARE = 16;
/** Panelin satırı ve en alttaki açıklama satırı. */
export const ROW = 56;
export const NOTE = 20;

type Room = Pick<DrawerView, 'center' | 'top' | 'bottom'>;
const clamp = (n: number, lo: number, hi: number) => Math.min(Math.max(n, lo), Math.max(lo, hi));

/** Ray ya da panel: yeri ve dişlisi. */
export interface Block {
  y: number;
  h: number;
  /** Dişlinin ortası. */
  gear: number;
  /** Dişli altta sığmıyor, üstte. */
  up: boolean;
}

/** Çentiğin ortasına hizalı, dişlisiyle birlikte aralıkta kalır. Çıkıntının yeri her durumda gövdenin içindedir: yerel
 *  çıkıntı alttadır ve görünmemeli. */
export function block(room: Room, h: number): Block {
  const fit = clamp(room.center - h / 2, room.top, room.bottom - h - GEAR_AT - GEAR_R);
  const y = clamp(fit, room.center + NUB.h / 2 - h, room.center - NUB.h / 2);
  // Aralığın 18 px'lik dış payının çoğu dişliye kullanılabilir.
  const up = y + h + GEAR_AT + GEAR_R > room.bottom + 14;
  return { y, h, up, gear: up ? y - GEAR_AT : y + h + GEAR_AT };
}

export const railHeight = (count: number, cell: number): number => count * cell + 2 * PAD;
export const cellTop = (rail: Block, i: number, cell: number): number => rail.y + PAD + i * cell;

/** Kartın yeri. İlk halkada rayın üstüne, sonuncuda altına yaslanır; bağlantı yalnız rayın içinde kalan kenarda. */
export function cardAt(rail: Block, i: number, count: number, cell: number): { y: number; h: number; above: boolean; below: boolean } {
  if (count === 1) return { y: rail.y, h: Math.max(CARD.h, rail.h), above: false, below: false };
  const [first, last] = [i === 0, i === count - 1];
  const y = first ? rail.y : last ? rail.y + rail.h - CARD.h : cellTop(rail, i, cell) + (cell - CARD.h) / 2;
  return { y, h: CARD.h, above: !first, below: !last };
}

/** Panelin boyu: başlık, satırlar, ipucu, varsa "Görünüm" satırı, "Çentikte ne açılsın" ve varsa açıklamaları. */
export const panelHeight = (rows: number, faces: boolean, notes = 0): number => 160 + rows * ROW + (faces ? 44 : 0) + (notes ? 5 + notes * NOTE : 0);

// ---- Görünen yer (`widgets_region`) ----
//
// Bildirilen kutuların dışı çizilmez, tıklamayı alttaki uygulamaya geçirir ve fareyi tutmaz.

export interface Rect {
  d0: number;
  d1: number;
  y0: number;
  y1: number;
}
/** Kenardaki sütun (omuzlar ve dişli dahil), yanındaki kart ya da panel, kartın iki bağlantısı. */
export interface Zone {
  edge: Rect;
  side: Rect | null;
  joint: Rect | null;
  /** Gövde bu hâlde raydan geniş: geçişte ara biçimler iki hâlin bütününü kaplar. */
  wide: boolean;
}

const column = (b: Block): Rect => ({
  d0: 0,
  d1: RAIL,
  y0: Math.min(b.y - FLARE, b.up ? b.gear - GEAR_R : Infinity),
  y1: Math.max(b.y + b.h + FLARE, b.up ? -Infinity : b.gear + GEAR_R),
});

export const nubZone = (center: number): Zone => ({ edge: { d0: 0, d1: NUB.w, y0: center - 30, y1: center + 30 }, side: null, joint: null, wide: false });

export function railZone(rail: Block, card: { y: number; h: number } | null): Zone {
  return {
    edge: column(rail),
    side: card && { d0: RAIL, d1: RAIL + CARD.w + 1, y0: card.y - 1, y1: card.y + card.h + 1 },
    joint: card && { d0: RAIL, d1: RAIL + FLARE, y0: card.y - FLARE, y1: card.y + card.h + FLARE },
    wide: false,
  };
}

export const panelZone = (panel: Block): Zone => ({
  edge: column(panel),
  side: { d0: 0, d1: PANEL_W + 1, y0: panel.y - 1, y1: panel.y + panel.h + 1 },
  joint: null,
  wide: true,
});

function hull(...list: (Rect | null)[]): Rect | null {
  const all = list.filter(r => r !== null);
  if (!all.length) return null;
  return { d0: Math.min(...all.map(r => r.d0)), d1: Math.max(...all.map(r => r.d1)), y0: Math.min(...all.map(r => r.y0)), y1: Math.max(...all.map(r => r.y1)) };
}

/** Bir hâlden ötekine giderken görülebilecek her yer. */
export function moving(from: Zone, to: Zone): Zone {
  if (from.wide || to.wide) return { edge: hull(from.edge, from.side, to.edge, to.side)!, side: null, joint: null, wide: true };
  return { edge: hull(from.edge, to.edge)!, side: hull(from.side, to.side), joint: hull(from.joint, to.joint), wide: false };
}

/** Pencere kutuları: x, y, genişlik, yükseklik. */
export function boxes(zone: Zone, side: Side, width: number): [number, number, number, number][] {
  return [zone.edge, zone.side, zone.joint]
    .filter(r => r !== null)
    .map(r => [side === 'right' ? width - r.d1 : r.d0, r.y0, r.d1 - r.d0, r.y1 - r.y0]);
}

/** Farenin üstünde olduğu halka; yoksa null. Rayın omuzları en yakın halkaya sayılır. */
export function ringUnder(rail: Block, count: number, cell: number, d: number, y: number): number | null {
  if (d < 0 || d > RAIL || y < rail.y - FLARE || y > rail.y + rail.h + FLARE) return null;
  // Dişli omuzun yanındadır.
  if (Math.hypot(d - RAIL / 2, y - rail.gear) <= GEAR_R + 2) return null;
  return clamp(Math.floor((y - rail.y - PAD) / cell), 0, count - 1);
}
