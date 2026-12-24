// 25 ve 26 Aralık'ın Noel ağacı (24.12.2026: rakam ağacı, yazısız; design/noel/noel-agaci.html görünüm A): ne zaman
// çıkacağı ve rakamların yeri. Saf; çizim island/tree-paint.ts, zamanlama island/shell/tree.svelte.ts.
import type { Size } from '../island/levels';

export const TREE_SIZE: Size = { w: 300, h: 246 };
/** Tuvalin boyu; altındaki 10 px boşluk. */
export const TREE_CANVAS: Size = { w: 300, h: 236 };
/** Bir tam dönüş. */
export const TREE_TURN_MS = 4200;
/** Açılış ve iki tur. */
export const TREE_MS = 8800;
/** Animasyon Az ya da Kapalı: duran ağaç. */
export const TREE_STILL_MS = 6000;

/** Bilgisayar açıldıktan (ya da kullanıcı döndükten) bu kadar sonra çıkar. */
export const TREE_WAIT_MS = 60_000;
const DAYS: readonly string[] = ['12-25', '12-26'];

/** `today`, `treeDay`: yerel gün ("2026-12-25", agenda.ts isoDay). Günde bir kez. */
export function treeDue(input: { on: boolean; treeDay: string; today: string }): boolean {
  return input.on && DAYS.includes(input.today.slice(5)) && input.treeDay !== input.today;
}

export const treeMs = (still: boolean): number => (still ? TREE_STILL_MS : TREE_MS);

export interface TreePoint {
  /** Satır: 0 tepe, 20 en alt dal, 21-23 gövde. */
  row: number;
  /** Gövdeye uzaklık (px). */
  r: number;
  /** Ağacın çevresindeki açı. */
  a: number;
  ch: '0' | '1';
  /** 0-3 ışık rengi, null: dal, 'trunk': gövde. */
  light: number | 'trunk' | null;
  /** Açılışta yerine uçuş: gecikme (ms) ve yandan geliş (px). */
  delay: number;
  from: number;
}

export interface Flake { x: number; y: number; v: number; ch: '0' | '1' }

export const LEAF_ROWS = 21;
export const TREE_ROWS = 24;
const TAU = Math.PI * 2;
/** Üç katlı siluet: [ilk satır, son satır, üst yarıçap, alt yarıçap]. */
const TIERS = [[0, 6, 5, 34], [6, 13, 20, 56], [13, 21, 34, 80]] as const;

function radius(row: number): number {
  for (const [a, b, r0, r1] of TIERS) if (row < b) return r0 + ((r1 - r0) * (row - a)) / (b - a - 1);
  return 0;
}

/** Rastgelelik sabit tohumlu: ağaç her seferinde aynı. */
export function buildTree(): { points: TreePoint[]; flakes: Flake[] } {
  let seed = 7;
  const rnd = () => (seed = (seed * 16807) % 2147483647) / 2147483647;
  const bit = () => (rnd() < 0.5 ? '0' : '1');
  const points: TreePoint[] = [];
  for (let row = 0; row < LEAF_ROWS; row++) {
    const r = radius(row);
    const n = Math.max(4, Math.round((TAU * r) / 9.5));
    const off = rnd() * TAU;
    for (let k = 0; k < n; k++) points.push({ row, r, a: off + (k * TAU) / n, ch: bit(), light: null, delay: rnd() * 260, from: (rnd() - 0.5) * 90 });
  }
  // Işık zinciri: ağaca sarılan sarmal; en yakın rakam ışığa döner, üst üste binmez.
  for (let k = 0; k < 40; k++) {
    const f = k / 39;
    const row = Math.round(1 + f * 19);
    const a = f * TAU * 3.6;
    let best: TreePoint | null = null;
    let near = Infinity;
    for (const p of points) {
      if (p.row !== row || p.light !== null) continue;
      const d = Math.abs(((((p.a - a) % TAU) + TAU * 1.5) % TAU) - Math.PI);
      if (d < near) {
        near = d;
        best = p;
      }
    }
    if (best) {
      best.light = k % 4;
      best.ch = '0';
    }
  }
  for (let row = LEAF_ROWS; row < TREE_ROWS; row++)
    for (let k = 0; k < 8; k++) points.push({ row, r: 10, a: (k * TAU) / 8, ch: k % 2 ? '1' : '0', light: 'trunk', delay: 0, from: 0 });
  const flakes = Array.from({ length: 20 }, () => ({ x: 8 + rnd() * 284, y: rnd() * TREE_CANVAS.h, v: 9 + rnd() * 12, ch: bit() }) as Flake);
  return { points, flakes };
}
