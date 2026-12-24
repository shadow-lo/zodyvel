// Noel ağacının tuval çizimi (parts/Tree.svelte). Rakamlar ve yıldız bir kez küçük resimlere çizilir, sonra her karede
// yalnız kopyalanır; sahne kapanınca hepsi bırakılır.
import { buildTree, TREE_CANVAS, TREE_ROWS, TREE_TURN_MS } from '../lib/tree';

const { w: W, h: H } = TREE_CANVAS;
const CX = W / 2;
const TAU = Math.PI * 2;
const TOP = 36;
const ROW = 8.1;
const CELL = 24;
const GREEN = ['#0d3a25', '#14593a', '#1c8a52', '#35c472', '#8df0ae'] as const;
const LIGHT = ['#ff5d5d', '#ffd24a', '#6fc3ff', '#ff9ad5'] as const;
const STAR = ['...#...', '...#...', '.#####.', '..###..', '.##.##.'];
const STAR_PX = 3.2;
const STAR_BOX = 48;
/** Yıldız dallar yerine oturunca belirir. */
const STAR_AT_MS = 1050;

const ease = (t: number) => (t >= 1 ? 1 : t <= 0 ? 0 : 1 - (1 - t) ** 3);

/** `t`: açılıştan beri geçen süre (ms); `still`: dönmeyen, tamamlanmış ağaç. */
export type Paint = (t: number, still?: boolean) => void;

export function treePainter(canvas: HTMLCanvasElement, dpr: number): Paint {
  canvas.width = Math.round(W * dpr);
  canvas.height = Math.round(H * dpr);
  const g = canvas.getContext('2d');
  if (!g) return () => {};
  g.scale(dpr, dpr);

  const box = (size: number, draw: (q: CanvasRenderingContext2D) => void) => {
    const c = document.createElement('canvas');
    c.width = c.height = Math.ceil(size * dpr);
    const q = c.getContext('2d');
    if (q) {
      q.scale(dpr, dpr);
      draw(q);
    }
    return c;
  };
  const sprites = new Map<string, HTMLCanvasElement>();
  const glyph = (ch: string, color: string, px: number, glow: boolean) => {
    const key = `${ch}${color}${px}${glow}`;
    let s = sprites.get(key);
    if (!s) {
      s = box(CELL, q => {
        q.font = `700 ${px}px Consolas, "Cascadia Mono", monospace`;
        q.textAlign = 'center';
        q.textBaseline = 'middle';
        if (glow) {
          q.shadowColor = color;
          q.shadowBlur = 7 * dpr;
        }
        q.fillStyle = color;
        q.fillText(ch, CELL / 2, CELL / 2 + 0.5);
      });
      sprites.set(key, s);
    }
    return s;
  };
  const put = (ch: string, color: string, px: number, x: number, y: number, alpha: number, glow = false) => {
    g.globalAlpha = alpha;
    g.drawImage(glyph(ch, color, px, glow), x - CELL / 2, y - CELL / 2, CELL, CELL);
  };
  const star = box(STAR_BOX, q => {
    q.fillStyle = '#ffd24a';
    q.shadowColor = '#ffb400';
    q.shadowBlur = 10 * dpr;
    const x0 = (STAR_BOX - 7 * STAR_PX) / 2;
    const y0 = (STAR_BOX - 5 * STAR_PX) / 2;
    STAR.forEach((r, y) => [...r].forEach((c, x) => c === '#' && q.fillRect(x0 + x * STAR_PX, y0 + y * STAR_PX, STAR_PX + 0.2, STAR_PX + 0.2)));
  });

  const { points, flakes } = buildTree();
  // Sıralanan nesneler her karede yeniden kurulmaz.
  const order = points.map(p => ({ p, z: 0, c: 0 }));

  return (t, still = false) => {
    const rot = still ? 0.6 : (t / TREE_TURN_MS) * TAU;
    g.clearRect(0, 0, W, H);
    for (const f of flakes) put(f.ch, '#8fa3c8', 8, f.x, (f.y + (f.v * t) / 1000) % H, 0.42);
    for (const o of order) {
      o.z = Math.sin(o.p.a + rot);
      o.c = Math.cos(o.p.a + rot);
    }
    order.sort((a, b) => a.z - b.z);
    for (const { p, z, c } of order) {
      const e = still ? 1 : ease((t - p.delay - (TREE_ROWS - 1 - p.row) * 34) / 520);
      if (!e) continue;
      const x = CX + c * p.r + p.from * (1 - e);
      const y = TOP + p.row * ROW + z * p.r * 0.13 - (1 - e) * 70;
      if (p.light === 'trunk') {
        if (z > 0) put(p.ch, z > 0.6 ? '#c08552' : '#7d5232', 10, x, y, e);
      } else if (p.light !== null) {
        const color = LIGHT[p.light % LIGHT.length]!;
        if (z > -0.15) put('0', color, 11, x, y, e * (0.8 + 0.2 * Math.sin(t / 330 + p.light * 1.7)), true);
        else put('0', color, 8, x, y, e * 0.16);
      } else if (z < -0.1) put(p.ch, GREEN[0], 8, x, y, e * 0.7);
      else {
        const lit = Math.max(1, Math.min(4, 1 + Math.floor((z * 0.75 - c * 0.35 + 0.1) * 3.6)));
        put(p.ch, GREEN[lit]!, 10, x, y, e);
      }
    }
    // Dönüşle daralıp genişler.
    const e = still ? 1 : ease((t - STAR_AT_MS) / 350);
    if (e) {
      const w = STAR_BOX * Math.max(0.16, Math.abs(Math.cos(rot)));
      g.globalAlpha = e;
      g.drawImage(star, CX - w / 2, 11 + (5 * STAR_PX) / 2 - STAR_BOX / 2, w, STAR_BOX);
    }
    g.globalAlpha = 1;
  };
}
