// Dock'un Piksel görünümü (design/piksel, design/piksel-kis; 24.12.2026): hangi temada açıldığı, zeminin iki ucu
// ve karoların üstündeki ince kar. Boy, köşe ve yerleşim değişmez; stiller pixel-dock.css, kar dock-snow.ts.
import { cells, type PixelTone } from '../lib/pixel';
import { themeOf } from '../lib/theme';
import { seeded } from '../island/pixel-ground';

/** Ayarlar › Dock › Tema; Rust `DOCK_THEMES` ile aynı, ilki varsayılan. */
export const DOCK_THEMES = ['same', 'plain', 'pixel'] as const;
export type DockTheme = (typeof DOCK_THEMES)[number];

/** Dock'un renklerini aldığı tema ve kare çizimle mi gösterileceği. Piksel'in rengi her zaman adanın `pixelTone`'u. */
export function dockLook(theme: string | undefined, layout: string): { layout: string; pixel: boolean } {
  if (theme === 'pixel') return { layout: 'pixel', pixel: true };
  return { layout, pixel: theme !== 'plain' && themeOf(layout).tone !== null };
}

// ---- Zemin ----

/** Bir ucun resmi (px). Küçük boyda alttan 48 px'i görünür. */
export const STRIP = { w: 330, h: 76 } as const;
export type Side = 'left' | 'right';
const STEP = 6;

/** Küçük kareler: köşeye yaklaştıkça parlar, resmin iç kenarında biter (ortada iki yarımın birleştiği yer görünmez). */
export function stripCells(side: Side, put: (x: number, y: number, alpha: number) => void): void {
  const random = seeded(side === 'right' ? 5 : 6);
  for (let y = 2; y < STRIP.h; y += STEP)
    for (let d = 1; d < STRIP.w; d += STEP) {
      const near = Math.max(0, 1 - Math.hypot(d, (STRIP.h - y) * 1.6) / 300);
      const alpha = near * near * 0.5 * (0.3 + random() * 0.7);
      if (alpha > 0) put(side === 'right' ? STRIP.w - d - 4 : d, y, alpha);
    }
}

/** Resmi bir kez çizer, `ready` ile `url(...)` değerini verir. Dönen işlev resmi bırakır. */
export function paintUrl(size: { w: number; h: number }, draw: (g: CanvasRenderingContext2D) => void, ready: (url: string | null) => void): () => void {
  let url: string | null = null;
  let live = true;
  const canvas = document.createElement('canvas');
  const dpr = Math.min(2, Math.max(1, window.devicePixelRatio || 1));
  canvas.width = Math.ceil(size.w * dpr);
  canvas.height = Math.ceil(size.h * dpr);
  const g = canvas.getContext('2d');
  if (g) {
    g.scale(dpr, dpr);
    draw(g);
    canvas.toBlob(blob => {
      if (!live || !blob) return;
      url = URL.createObjectURL(blob);
      ready(`url("${url}")`);
    });
  }
  return () => {
    live = false;
    if (!url) return;
    URL.revokeObjectURL(url);
    ready(null);
  };
}

/** Dock'un bir ucu. */
export function paintStrip(tone: PixelTone, side: Side, ready: (url: string | null) => void): () => void {
  return paintUrl(STRIP, g => {
    const x = side === 'right' ? STRIP.w : 0;
    const haze = g.createRadialGradient(x, STRIP.h, 0, x, STRIP.h, 260);
    haze.addColorStop(0, `rgb(${tone.haze} / 0.42)`);
    haze.addColorStop(1, `rgb(${tone.haze} / 0)`);
    g.fillStyle = haze;
    g.fillRect(0, 0, STRIP.w, STRIP.h);
    g.fillStyle = `rgb(${tone.dot})`;
    stripCells(side, (cx, cy, a) => {
      g.globalAlpha = a;
      g.fillRect(cx, cy, 3, 3);
    });
  }, ready);
}

// ---- Karoların üst kenarındaki kar (durağan) ----

const CAPS = ['.##########.# ..######.....', '#.######## .....##...'].map(s => s.split(' '));
/** Solda ve sağda duran iki küçük kar örtüsü: arka plan resmi. */
export const TILE_SNOW: readonly string[] = CAPS.map(map => {
  const w = map[0]!.length * 3;
  const svg = `<svg xmlns='http://www.w3.org/2000/svg' width='${w}' height='6' viewBox='0 0 ${w} 6'><path fill='#eef9ff' fill-opacity='.85' d='${cells(map, 3)}'/></svg>`;
  return `url("data:image/svg+xml,${encodeURIComponent(svg)}")`;
});
