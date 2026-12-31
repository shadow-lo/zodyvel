// Rayın gövdesi tek bir yaydır: eni, boyu, yeri, kartı ve dişlisi aynı anda, bulunduğu yerden ve hızla yeni hedefe
// gider. Kareler hareket başlarken hesaplanır, oynatmayı tarayıcı yapar (yalnız transform). Saf, testli.
import { CARD, NUB, PANEL_W, RAIL, type Block, type cardAt, type Side } from './layout';

/** Köşe parçalarının çizildiği yarıçap; ekranda ölçeklenir. */
export const R = 16;
/** Kenara ve karta bağlanan içbükey parçanın yarıçapı. */
export const S = 16;

/**
 * Gövdenin bütün sayıları.
 * r köşe · q kenardaki omuz · w, h, y ray ya da panel · tw, th, ty kart · a, c kartın üst ve alt bağlantısı (0–1)
 * gy dişlinin ortası (pencerenin üstünden) · gs dişlinin, ds noktanın ölçeği
 */
export interface Shape {
  r: number;
  q: number;
  w: number;
  h: number;
  y: number;
  tw: number;
  th: number;
  ty: number;
  a: number;
  c: number;
  gy: number;
  gs: number;
  ds: number;
}
type Key = keyof Shape;

/** Yayın hızı ve sönümü. */
export type Spring = readonly [speed: number, damping: number];
export const MOVE: Spring = [14, 0.9];
export const PANEL_MOVE: Spring = [10.5, 0.9];
export const CLOSE: Spring = [9, 0.9];

/** Yayın gözle görülür biçimde durması (sn). */
export const settle = ([speed]: Spring): number => 8.4 / speed;

interface Wave {
  to: number;
  /** Hedefe uzaklık ve hız payı. */
  a: number;
  b: number;
  o: number;
  z: number;
}

/** Konum ve hız, `t` saniye sonra. */
function at({ to, a, b, o, z }: Wave, t: number): [number, number] {
  const k = z * o;
  const d = o * Math.sqrt(1 - z * z);
  const e = Math.exp(-k * t);
  const c = Math.cos(d * t);
  const s = Math.sin(d * t);
  return [to + e * (a * c + b * s), e * ((b * d - k * a) * c - (a * d + k * b) * s)];
}

export class Body {
  #waves: Record<Key, Wave>;

  constructor(start: Shape) {
    this.#waves = Object.fromEntries(Object.entries(start).map(([k, to]) => [k, { to, a: 0, b: 0, o: MOVE[0], z: MOVE[1] }])) as Record<Key, Wave>;
  }

  /** Yeni hedef. `t`: önceki hedefin üstünden geçen süre (sn). `jump`: hareket yok, doğrudan yerine geçer. */
  aim(goal: Partial<Shape>, [o, z]: Spring, t: number, jump = false): void {
    const d = o * Math.sqrt(1 - z * z);
    for (const k of Object.keys(this.#waves) as Key[]) {
      const wave = this.#waves[k];
      const to = goal[k] ?? wave.to;
      const [x, speed] = jump ? [to, 0] : at(wave, t);
      this.#waves[k] = { to, o, z, a: x - to, b: (speed + z * o * (x - to)) / d };
    }
  }

  /** Görünmeyen bir parçayı bekletmeden yerine koyar (kart ilk açılırken doğacağı yer). */
  put(part: Partial<Shape>): void {
    for (const [k, to] of Object.entries(part)) this.#waves[k as Key] = { ...this.#waves[k as Key], to, a: 0, b: 0 };
  }

  shape(t: number): Shape {
    const s = Object.fromEntries(Object.entries(this.#waves).map(([k, wave]) => [k, at(wave, t)[0]])) as unknown as Shape;
    for (const k of ['tw', 'gs', 'ds', 'a', 'c'] as const) s[k] = Math.max(0, s[k]);
    return s;
  }

  /** Durduğu hâl. */
  get goal(): Shape {
    return Object.fromEntries(Object.entries(this.#waves).map(([k, wave]) => [k, wave.to])) as unknown as Shape;
  }
}

export const place = (x: number, y: number, sx = 1, sy = sx): string => `translate(${x.toFixed(2)}px,${y.toFixed(2)}px) scale(${sx.toFixed(4)},${sy.toFixed(4)})`;

/**
 * Siyah parçalar. x kenardan içeri doğru eksidir: sol kenarda bütün gövde aynadan çizilir.
 * Karelerin eni ve boyu 100 px'tir, köşeler yalnız eşit ölçeklenir (yuvarlak kalır).
 * Kenara bağlı gövde: iki dikdörtgen, iki köşe, iki omuz. `corner`: köşe parçasının çizildiği yarıçap.
 */
export const BODY = {
  wide: s => place(-s.w + s.r - 0.6, s.y, (s.w - s.r + 2) / 100, s.h / 100),
  tall: s => place(-s.w, s.y + s.r - 0.6, (s.r + 1) / 100, (s.h - 2 * s.r + 1.2) / 100),
  tl: (s, corner) => place(-s.w, s.y, s.r / corner),
  bl: (s, corner) => place(-s.w, s.y + s.h - s.r, s.r / corner),
  up: s => place(-S, s.y - S + 0.4, s.q / S),
  down: s => place(-S, s.y + s.h - 0.4, s.q / S),
} satisfies Record<string, (s: Shape, corner: number) => string>;
/** Rayın bütün siyah parçaları: gövdesi ve kartı. */
const BLACK = {
  ...BODY,
  // Kart: aynı parçalar, rayın iç kenarından başlar.
  cwide: s => place(-inner(s) - s.tw + s.r - 0.6, s.ty, (s.tw + 3) / 100, s.th / 100),
  ctall: s => place(-inner(s) - s.tw, s.ty + s.r - 0.6, (s.r + 1) / 100, (s.th - 2 * s.r + 1.2) / 100),
  ctl: s => place(-inner(s) - s.tw, s.ty, s.r / R),
  cbl: s => place(-inner(s) - s.tw, s.ty + s.th - s.r, s.r / R),
  cup: s => place(-inner(s) - S + 0.4, s.ty - S + 0.4, s.a),
  cdown: s => place(-inner(s) - S + 0.4, s.ty + s.th - 0.4, s.c),
} satisfies Record<string, (s: Shape, corner: number) => string>;
const inner = (s: Shape): number => Math.min(s.w, RAIL);

export type BlackPiece = keyof typeof BLACK;
export const BLACK_PIECES = Object.keys(BLACK) as BlackPiece[];
export type Piece = BlackPiece | 'dot' | 'rings' | 'card' | 'gear' | 'panel';

/** Bir andaki bütün parçaların yeri. */
export function pieces(s: Shape, side: Side, center: number): Record<Piece, string> {
  const out = Object.fromEntries(BLACK_PIECES.map(k => [k, BLACK[k](s, R)])) as Record<Piece, string>;
  // İçerikler yazı taşır, aynalanmaz: x'i kenara göre çevrilir. Hepsi kendi kenarına yaslıdır.
  const m = side === 'right' ? 1 : -1;
  out.dot = place((-m * NUB.w) / 2, center, s.ds);
  out.rings = place(m * Math.max(0, (RAIL - s.w) / 2), 0);
  out.card = place(-m * RAIL, s.ty);
  out.gear = place((-m * inner(s)) / 2, s.gy, s.gs);
  out.panel = place(m * (PANEL_W - s.w), s.y);
  return out;
}

/** Hareketin kareleri: parça başına transform dizisi ve ortak zamanları (0–1). Başta sık, sonda seyrek. */
export function frames<P extends string>(body: Body, duration: number, draw: (s: Shape) => Record<P, string>): { offsets: number[]; steps: Record<P, string>[] } {
  const n = 44;
  const offsets = Array.from({ length: n + 1 }, (_, i) => (i / n) ** 1.35);
  return { offsets, steps: offsets.map(o => draw(body.shape(o * duration))) };
}

/** Kapalı hâl: çentiğin çizdiği çıkıntıyla aynı ölçüler (Rust `notch.rs` `NUB`, `NUB_H`, `DOT_AT`, `DOT_R`). */
export const nubShape = (center: number): Shape => ({
  r: NUB.r,
  q: NUB.q,
  w: NUB.w,
  h: NUB.h,
  y: center - NUB.h / 2,
  tw: 0,
  th: NUB.h,
  ty: center - NUB.h / 2,
  a: 0,
  c: 0,
  gy: center + NUB.h / 2 - 16,
  gs: 0,
  ds: 1,
});

/** Ray ya da panel (`w`) açık, kart kapalı. */
const openShape = (b: Block, w: number): Partial<Shape> => ({ r: R, q: 14, w, h: b.h, y: b.y, tw: 0, a: 0, c: 0, gy: b.gear, gs: 1, ds: 0 });
/** Kapalı kartın gövdesi rayın ortasında, altında saklanır. */
export const railShape = (b: Block): Partial<Shape> => ({ ...openShape(b, RAIL), th: 44, ty: b.y + b.h / 2 - 22 });
/** Panel açılırken kart boyu değişmeden kenara çekilir. */
export const panelShape = (b: Block): Partial<Shape> => openShape(b, PANEL_W);

export const cardShape = (card: ReturnType<typeof cardAt>): Partial<Shape> => ({
  tw: CARD.w,
  th: card.h,
  ty: card.y,
  a: card.above ? 1 : 0,
  c: card.below ? 1 : 0,
});
/** İlk kart 44 px boyunda, yerinin ortasından doğar. */
export const cardSeed = (card: ReturnType<typeof cardAt>): Partial<Shape> => ({ th: 44, ty: card.y + (card.h - 44) / 2 });
