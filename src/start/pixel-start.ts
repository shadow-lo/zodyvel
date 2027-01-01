// Başlat menüsünün Piksel görünümü (design/piksel-baslat, 24.12.2026): simgelerin karşılığı, bir kez çizilen zemin
// ve karın ölçüsü. Yerleşim ve boy değişmez; stiller pixel-start.css, kar StartSnow.svelte.
import type { WxKind } from '../dock/flyout/widgets';
import { grid, seeded } from '../island/pixel-ground';
import type { SnowSize } from '../island/pixel-snow';
import { led, type PixelIcon, type PixelTone } from '../lib/pixel';

// ---- Simgeler ----

/** StartIcon adları: kare haritası ve Şeker'deki rengi. */
export const START_PIXELS = {
  home: ['home', '#ffd97a'],
  apps: ['start', '#8fc6ff'],
  files: ['folder', '#ffc39a'],
  projects: ['ai', '#ffb38a'],
  sessions: ['ai', '#ffb38a'],
  search: ['find', '#8fc6ff'],
  settings: ['set', '#c7b4ff'],
  windows: ['win', '#8fc6ff'],
  equals: ['equals', '#8fe8b4'],
  web: ['globe', '#8fc6ff'],
  doc: ['file', '#8fc6ff'],
  note: ['file', '#8fc6ff'],
  image: ['image', '#8fe8b4'],
  down: ['download', '#8be6e0'],
  power: ['power', '#ff9fc6'],
  dock: ['pc', '#8fc6ff'],
  lock: ['lock', '#ffd97a'],
  sleep: ['moon', '#c7b4ff'],
  hibernate: ['flake', '#8fc6ff'],
  signout: ['exit', '#ffc39a'],
  restart: ['restart', '#8be6e0'],
  pen: ['edit', '#8fe8b4'],
  calendar: ['cal', '#8fc6ff'],
  todos: ['check', '#8fe8b4'],
  music: ['music', '#ff9fc6'],
  weather: ['partDay', '#ffd97a'],
  clock: ['clock', '#ffd97a'],
  limit: ['meter', '#ff9d9d'],
  usage: ['chart', '#ffc39a'],
  changes: ['fork', '#8be6e0'],
  timer: ['timer', '#ff9d9d'],
  system: ['pc', '#8be6e0'],
  check: ['ok', ''],
  plus: ['plus', ''],
  close: ['x', ''],
} as const satisfies Record<string, readonly [PixelIcon, string]>;
export type StartIconName = keyof typeof START_PIXELS;

/** Çizilen boy (px): kareler 2 px'in katı, en küçük işaretler 11. Yer kaplayan boy `size` olarak kalır. */
export const drawnSize = (n: 7 | 11, size: number): number => (n === 11 ? Math.max(1, Math.round(size / 22)) * 22 : size < 14 ? 11 : 14);

export const WX_PIXELS: Readonly<Record<WxKind, PixelIcon>> = { sun: 'sun', moon: 'moon', 'part-day': 'partDay', 'part-night': 'partNight', cloud: 'cloud', fog: 'fog', rain: 'rain', snow: 'snow', storm: 'storm' };

/** Saat, süre, yüzde ve derece küçük karelerden; başka yazı ("3 iş") bugünkü gibi kalır. */
export const ledText = (on: boolean, text: string) => led(on, text, undefined, true);

// ---- Zemin ----

export interface GroundSize {
  look: 'island' | 'band';
  w: number;
  h: number;
}

/** Zemini çizer: renk, görünüm ve boy başına bir kez, 1:1. */
export function paintGround(canvas: HTMLCanvasElement, tone: PixelTone, { look, w, h }: GroundSize): void {
  const dpr = Math.min(2, Math.max(1, window.devicePixelRatio || 1));
  canvas.width = Math.ceil(w * dpr);
  canvas.height = Math.ceil(h * dpr);
  canvas.style.width = `${canvas.width / dpr}px`;
  canvas.style.height = `${canvas.height / dpr}px`;
  const g = canvas.getContext('2d', { alpha: false });
  if (!g) return;
  g.scale(dpr, dpr);
  const sky = g.createLinearGradient(0, 0, 0, h);
  tone.sky.forEach((c, i) => sky.addColorStop(i / (tone.sky.length - 1), c));
  g.fillStyle = sky;
  g.fillRect(0, 0, w + 1, h + 1);
  const r = look === 'island' ? 360 : 460;
  const lights = [
    { x: w - 70, y: 20, r, a: 0.24 },
    { x: 60, y: h - 30, r, a: 0.22 },
  ];
  for (const l of lights) {
    const haze = g.createRadialGradient(l.x, l.y, 0, l.x, l.y, r);
    haze.addColorStop(0, `rgb(${tone.haze} / ${l.a})`);
    haze.addColorStop(1, `rgb(${tone.haze} / 0)`);
    g.fillStyle = haze;
    g.fillRect(l.x - r, l.y - r, r * 2, r * 2);
  }
  const random = seeded(4);
  g.fillStyle = `rgb(${tone.dot})`;
  grid(w, h, 2, lights, (x, y, a) => {
    g.globalAlpha = a;
    g.fillRect(x, y, 3, 3);
  }, near => 0.04 + near * near * 0.3 * (0.35 + random() * 0.65));
}

// ---- Kar ----

/** Adadakinden seyrek; yığın alçak, güç düğmesini örtmez. */
export const startSnow = (look: 'island' | 'band'): SnowSize => ({ flakes: look === 'island' ? 90 : 130, peak: { left: 9, right: 6 }, middle: 1, bar: 60, light: 0.85 });
/** Bu kadar dokunulmazsa kar yavaşlayıp durur. */
export const START_SNOW_IDLE_MS = 12_000;
