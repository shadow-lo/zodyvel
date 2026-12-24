// Piksel zemininin yerleşimi (PixelGround.svelte çizer): ışıkların yeri ve küçük karelerin parlaklığı. Her açılışta aynı
// desen çıkar (sabit tohum).

export const GROUND_LIGHTS = [
  { x: 650, y: 20, r: 340, a: 0.22 },
  { x: 70, y: 440, r: 320, a: 0.2 },
] as const;

/** Bildirim kartı ve küçük pencerelerin zemini (pixel-card.ts): sağ alta yaslı tek resim. Boyu, liste açılınca uzayan
 *  kartta da yeter. */
export const CARD = { w: 560, h: 300 } as const;
export const CARD_LIGHTS = [
  { x: 530, y: 310, r: 230, a: 0.34 },
  { x: 20, y: 140, r: 170, a: 0.12 },
] as const;

type Light = { readonly x: number; readonly y: number; readonly r: number };
const STEP = 6;

/** Sabit tohumlu 0..1 üreteci. */
export function seeded(seed: number): () => number {
  let s = seed;
  return () => {
    s = (s + 0x6d2b79f5) | 0;
    let t = Math.imul(s ^ (s >>> 15), 1 | s);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

/** Her küçük kare için yer ve saydamlık: ışığa yaklaştıkça parlar. */
export function groundCells(w: number, h: number, put: (x: number, y: number, alpha: number) => void): void {
  const random = seeded(4);
  grid(w, h, 2, GROUND_LIGHTS, put, near => 0.045 + near * near * 0.3 * (0.35 + random() * 0.65));
}

/** Aynı kareler kartın boyunda. */
export function cardCells(put: (x: number, y: number, alpha: number) => void): void {
  const random = seeded(9);
  grid(CARD.w, CARD.h, 1, CARD_LIGHTS, put, near => 0.03 + near * near * 0.42 * (0.3 + random() * 0.7));
}

/** Kareleri dizer; `alpha` ışığa yakınlıktan (0..1) saydamlığı verir. */
export function grid(w: number, h: number, from: number, lights: readonly Light[], put: (x: number, y: number, alpha: number) => void, alpha: (near: number) => number): void {
  for (let y = from; y < h; y += STEP)
    for (let x = from; x < w; x += STEP) {
      let near = 0;
      for (const l of lights) near = Math.max(near, 1 - Math.hypot(x - l.x, y - l.y) / l.r);
      put(x, y, alpha(near));
    }
}
