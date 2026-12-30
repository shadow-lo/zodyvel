// Dilimli yuvarlağın ölçüleri ve hesabı. Saf işlevler: DOM ve durum yok.
//
// Çizim 600'lük bir karede, merkez (300, 300). Açı 0 sağ, saat yönünde artar; ilk dilim tepede.

const TAU = 2 * Math.PI;
export const BOX = 600;
const C = BOX / 2;

/** İlk halkanın iç ve dış, ikinci halkanın iç ve dış yarıçapı. */
export const R = { hub: 78, in: 190, out0: 199, out1: 288 } as const;
/** Simgelerin yarıçapları. */
export const ICON_R = { in: 135, out: 244 } as const;
/** Bu yarıçaptan sonrası ikinci halkanın alanı. */
const EDGE = 194;
/** Menünün en dış yarıçapı. */
export const EXTENT = 296;
/** İkinci halkada bir dilimin yay boyu. */
const STEP = 97;

export const MIN_ITEMS = 4;
export const MAX_ITEMS = 10;
export const MAX_SUB = 8;

type Point = readonly [number, number];

export const at = (r: number, a: number): Point => [C + Math.cos(a) * r, C + Math.sin(a) * r];
const s = (p: Point) => `${p[0].toFixed(1)} ${p[1].toFixed(1)}`;

/** İlk halkada bir dilimin yarı açısı. */
export const half = (count: number) => Math.PI / count;
export const angle = (index: number, count: number) => -Math.PI / 2 + index * 2 * half(count);

/** İkinci halkada bir dilimin yarı açısı. */
export const SUB_HALF = STEP / ICON_R.out / 2;
/** Kategorinin alt öğelerinin açıları: kategorinin yönünde ortalanır. */
export const subAngles = (parent: number, count: number): number[] =>
  Array.from({ length: count }, (_, j) => parent + (j - (count - 1) / 2) * 2 * SUB_HALF);

/** Köşeleri yuvarlak dilim; aradaki boşluk (`gap`) içte ve dışta eşit. */
export function wedge(r0: number, r1: number, a0: number, a1: number, gap = 5, corner = 12): string {
  const off = (r: number) => Math.asin(gap / 2 / r);
  const inner = Math.min(corner, 7);
  const big = a1 - a0 > Math.PI ? 1 : 0;
  // `end`: dilimin son kenarı; `k`: köşeden yay boyunca uzaklık.
  const p = (r: number, end: boolean, k = 0) => s(at(r, end ? a1 - off(r) - k / r : a0 + off(r) + k / r));
  const edge = (r: number, dr: number, end: boolean) => s(at(r + dr, end ? a1 - off(r + dr) : a0 + off(r + dr)));
  return (
    `M${edge(r0, inner, false)}L${edge(r1, -corner, false)}Q${p(r1, false)} ${p(r1, false, corner)}` +
    `A${r1} ${r1} 0 ${big} 1 ${p(r1, true, corner)}Q${p(r1, true)} ${edge(r1, -corner, true)}` +
    `L${edge(r0, inner, true)}Q${p(r0, true)} ${p(r0, true, inner)}` +
    `A${r0} ${r0} 0 ${big} 0 ${p(r0, false, inner)}Q${p(r0, false)} ${edge(r0, inner, false)}z`
  );
}

/** Düz köşeli dilim. */
export function flat(r0: number, r1: number, a0: number, a1: number): string {
  const p = 1.8 / r1;
  const q = 1.8 / r0;
  const big = a1 - a0 > Math.PI ? 1 : 0;
  return `M${s(at(r1, a0 + p))}A${r1} ${r1} 0 ${big} 1 ${s(at(r1, a1 - p))}L${s(at(r0, a1 - q))}A${r0} ${r0} 0 ${big} 0 ${s(at(r0, a0 + q))}z`;
}

/** `r` yarıçapında, `a` çevresinde kısa yay. */
export const arc = (r: number, a: number, spread: number) =>
  `M${s(at(r, a - spread))}A${r} ${r} 0 0 1 ${s(at(r, a + spread))}`;

/** Kategori okunun yeri ve yönü. */
export const chevron = (a: number) => `translate(${s(at(R.in - 12, a))}) rotate(${((a * 180) / Math.PI).toFixed(1)})`;

export interface Hit {
  item: number;
  sub: number;
}

/** İki açının en kısa farkı, 0 ile π arası. */
const apart = (a: number, b: number) => Math.abs(((((a - b + 3 * Math.PI) % TAU) + TAU) % TAU) - Math.PI);

/**
 * Merkeze göre (x, y) neyi seçer. `open`: açık kategori. Yön sonsuza uzanır: dilimin dışına taşan imleç de onu seçer.
 */
export function hit(x: number, y: number, count: number, open: { item: number; count: number } | null): Hit {
  const r = Math.hypot(x, y);
  const a = Math.atan2(y, x);
  if (open && r > EDGE) {
    const reach = 1.6 * SUB_HALF;
    let best = -1;
    let least = reach;
    subAngles(angle(open.item, count), open.count).forEach((b, j) => {
      const d = apart(a, b);
      if (d < least) [least, best] = [d, j];
    });
    return { item: open.item, sub: best };
  }
  if (r < R.hub - 2) return { item: open ? open.item : -1, sub: -1 };
  const n = Math.round((a + Math.PI / 2) / (TAU / count));
  return { item: ((n % count) + count) % count, sub: -1 };
}

/** Tıklama menünün dışında mı (kapatır). */
export const outside = (x: number, y: number, subOpen: boolean) => Math.hypot(x, y) > (subOpen ? EXTENT + 6 : R.in + 10);
export const onHub = (x: number, y: number) => Math.hypot(x, y) < R.hub - 2;

/** `from` derecesinden `to` yönüne en kısa yoldan dönüş (gösterge ters yönde tam tur atmasın). */
export const turn = (from: number, to: number) => from + ((((to - from + 540) % 360) + 360) % 360) - 180;
