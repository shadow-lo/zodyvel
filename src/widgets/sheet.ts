// Widget çekmecesinin gövdesi: raydaki yay (rail/spring.ts), kendi ölçüleriyle. Kapalıyken çentiğin çizdiği biçimdedir,
// açılınca panelin kutusunu örter. Kısayollar çentiğinin tek widget'lık paneli çubuktan ayrı durur, dört köşesi yuvarlaktır.
// Saf, testli.
import type { DrawerView } from './drawer-layout';
import { NUB_HEIGHT } from './rail/layout';
import { BODY, nubShape, place, S, type Shape } from './rail/spring';

/** Panelin eni ve köşesi. */
export const SHEET = { w: 400, r: 28 } as const;
export const SOLO = { w: 330, r: 26 } as const;
/** İnce çentiğin gövdesi (Rust `notch.rs` `SLIM`, `SLIM_H`): omuzlarıyla 124 px. */
export const SLIM = { w: 12, h: 110, r: 6, q: 7 } as const;

type View = Pick<DrawerView, 'offset' | 'center' | 'notch'>;
export const sizeOf = (v: Pick<DrawerView, 'offset'>) => (v.offset > 0 ? SOLO : SHEET);

/** Kapalı hâl: açıldığı çentik. Çubuktan ayrı panel onun yanında küçük bir parçadan doğar. `h`: panelin boyu. */
export function shutShape(v: View, h: number): Shape {
  const nub = nubShape(v.center);
  if (!v.offset && v.notch === NUB_HEIGHT) return nub;
  const tall = v.offset ? Math.min(v.notch, h) * 0.6 : SLIM.h;
  return { ...nub, w: SLIM.w, r: SLIM.r, q: v.offset ? 0 : SLIM.q, h: tall, y: v.center - tall / 2 };
}
export const openShape = (v: Pick<DrawerView, 'offset'>, y: number, h: number): Partial<Shape> => ({ w: sizeOf(v).w, r: sizeOf(v).r, q: v.offset ? 0 : 14, y, h });

/** Kenara bağlı gövdenin ve ayrı duranın parçaları; `slide` içeriktir, gövdeyle birlikte kenardan çıkar. */
const FREE = {
  wide: s => place(-s.w + s.r - 0.6, s.y, Math.max(0, s.w - 2 * s.r + 1.2) / 100, s.h / 100),
  tall: BODY.tall,
  tl: BODY.tl,
  bl: BODY.bl,
  side: s => place(-s.r - 1, s.y + s.r - 0.6, (s.r + 1) / 100, (s.h - 2 * s.r + 1.2) / 100),
  tr: (s, R) => place(-s.r, s.y, s.r / R),
  br: (s, R) => place(-s.r, s.y + s.h - s.r, s.r / R),
} satisfies Record<string, (s: Shape, R: number) => string>;
export type SheetPiece = keyof typeof BODY | keyof typeof FREE | 'slide';
export const ATTACHED_PIECES = Object.keys(BODY) as SheetPiece[];
export const FREE_PIECES = Object.keys(FREE) as SheetPiece[];

export function sheetPieces(s: Shape, v: Pick<DrawerView, 'offset' | 'side'>): Record<SheetPiece, string> {
  const { w, r } = sizeOf(v);
  const set: Record<string, (s: Shape, R: number) => string> = v.offset ? FREE : BODY;
  const out = Object.fromEntries(Object.entries(set).map(([k, at]) => [k, at(s, r)])) as Record<SheetPiece, string>;
  out.slide = place(v.offset ? 0 : (v.side === 'right' ? 1 : -1) * (w - s.w), 0);
  return out;
}

/** Gövdenin bir kartın yerini (`y0`–`y1`) örttüğü an (ms): kart siyahın dışına taşmadan, yeri açılır açılmaz belirir. */
export function covered(at: (t: number) => Shape, y0: number, y1: number, w: number): number {
  for (let i = 0; i <= 60; i++) {
    const s = at(i / 100);
    if (s.y <= y0 + 10 && s.y + s.h >= y1 - 10 && s.w >= w * 0.8) return i * 10;
  }
  return 600;
}

type Rect = [x: number, y: number, w: number, h: number];
/** Pencerenin görünen yeri (`widgets_region`), dıştan içe: panel ve kenardaki omuzları. `from` verilirse hareket
 *  sürüyordur: iki hâlin bütünü. */
export function region(to: Pick<Shape, 'w' | 'h' | 'y'>, from: Pick<Shape, 'w' | 'h' | 'y'> | null, v: Pick<DrawerView, 'offset' | 'side'>, width: number): Rect[] {
  const box = (w: number, y: number, h: number): Rect => [v.side === 'right' ? width - v.offset - w : v.offset, y, w, h];
  if (from) {
    // Yay hedefini bir iki piksel aşar.
    const [top, bottom] = [Math.min(to.y, from.y) - S, Math.max(to.y + to.h, from.y + from.h) + S];
    return [box(Math.max(to.w, from.w) + 4, top, bottom - top)];
  }
  return v.offset ? [box(to.w, to.y, to.h)] : [box(to.w, to.y, to.h), box(S, to.y - S, to.h + 2 * S)];
}
