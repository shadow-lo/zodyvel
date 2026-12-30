// Dock'tan açılan panellerin (takvim, ses, güç, karolar, gizli simgeler, sağ tık menüsü) ve pencere önizlemesinin Piksel
// görünümü: zemin, simgelerin Şeker'deki rengi, pil. Yer, boy ve hareket değişmez; stiller pixel-panel.css.
import { cells, type PixelIcon, type PixelTone } from '../../lib/pixel';
import { seeded } from '../../island/pixel-ground';
import { paintUrl } from '../pixel-dock';
import type { TileId } from '../tiles';

// ---- Zemin ----

/** Köşe resminin boyu (px). Panel daha uzunsa üstü düz renkte kalır; resim kenarlarında tamamen söner. */
export const CORNER = { w: 330, h: 300 } as const;
export type Corner = 'end' | 'start';
const STEP = 6;

/** Küçük kareler: `end` sağ alt köşeye, `start` sol üst köşeye yaklaştıkça parlar. */
export function cornerCells(corner: Corner, put: (x: number, y: number, alpha: number) => void): void {
  const random = seeded(corner === 'end' ? 9 : 10);
  const top = corner === 'end' ? 0.42 : 0.24;
  for (let y = 1; y + 3 < CORNER.h; y += STEP)
    for (let x = 1; x + 3 < CORNER.w; x += STEP) {
      const near = Math.max(0, 1 - Math.hypot(x, y) / 290);
      const alpha = near * near * top * (0.3 + random() * 0.7);
      if (alpha > 0) put(corner === 'end' ? CORNER.w - x - 3 : x, corner === 'end' ? CORNER.h - y - 3 : y, alpha);
    }
}

/** Köşeyi bir kez çizer, `ready` ile `url(...)` değerini verir. Dönen işlev resmi bırakır. */
export function paintCorner(tone: PixelTone, corner: Corner, ready: (url: string | null) => void): () => void {
  return paintUrl(CORNER, g => {
    const x = corner === 'end' ? CORNER.w : 0;
    const y = corner === 'end' ? CORNER.h : 0;
    const haze = g.createRadialGradient(x, y, 0, x, y, 280);
    haze.addColorStop(0, `rgb(${tone.haze} / ${corner === 'end' ? 0.34 : 0.16})`);
    haze.addColorStop(1, `rgb(${tone.haze} / 0)`);
    g.fillStyle = haze;
    g.fillRect(0, 0, CORNER.w, CORNER.h);
    g.fillStyle = `rgb(${tone.dot})`;
    cornerCells(corner, (cx, cy, a) => {
      g.globalAlpha = a;
      g.fillRect(cx, cy, 3, 3);
    });
  }, ready);
}

// ---- Simgeler ----

/** Renkli simgeli tonda (Şeker) simgelerin rengi; burada olmayan ortak simge renginde kalır. */
export const PANEL_COLORS: Partial<Record<PixelIcon, string>> = {
  vol: '#8fe8b4',
  volLow: '#8fe8b4',
  music: '#ff9fc6',
  head: '#c7b4ff',
  box: '#8be6e0',
  bell: '#ffd97a',
  wifi: '#8fc6ff',
  bt: '#8fc6ff',
  moon: '#c7b4ff',
  flake: '#8fc6ff',
  lock: '#ffd97a',
  exit: '#8fe8b4',
  restart: '#8be6e0',
  power: '#ff9fc6',
  win: '#8fc6ff',
  pin: '#ff9fc6',
  unpin: '#ff9fc6',
  shield: '#8fe8b4',
  folder: '#ffc39a',
  file: '#8fc6ff',
  todo: '#8fe8b4',
  spark: '#ffb38a',
  sun: '#ffd97a',
  partDay: '#ffd97a',
  drop: '#8fc6ff',
  chart: '#ffc39a',
  timer: '#ff9d9d',
  branch: '#cfd6ea',
  cal: '#8fc6ff',
};

/** Sağ tık menüsünün simge adları (Menu.svelte ICONS). */
export const MENU_PIXELS: Readonly<Record<string, PixelIcon>> = {
  plus: 'plus',
  window: 'win',
  pin: 'pin',
  unpin: 'unpin',
  shield: 'shield',
  folder: 'folder',
  list: 'todo',
  open: 'ne',
  file: 'file',
  close: 'x',
  end: 'bang',
};

/** Widget panelindeki satırların simgeleri. */
export const TILE_PIXELS: Readonly<Record<TileId, PixelIcon>> = {
  ai: 'spark',
  music: 'music',
  weather: 'partDay',
  water: 'drop',
  system: 'chart',
  todos: 'todo',
  timer: 'timer',
  github: 'branch',
  calendar: 'cal',
};

/** Çizilen boy (px): 11'lik harita 22 ya da büyük yerde 44, 7'lik 14; yalnız çok küçük yerde (13 px altı) 7'lik 7 px olur. */
export const pixSize = (n: 7 | 11, box: number): number => (n === 11 ? (box < 33 ? 22 : 44) : box < 13 ? 7 : 14);

// ---- Pil ----

/** Pil haritası: 11 kare, içinde doluluğa göre 0–7 sütun. */
export function batteryRows(percent: number): string[] {
  const full = Math.round((Math.max(0, Math.min(100, percent)) / 100) * 7);
  const body = `#${'#'.repeat(full)}${'.'.repeat(7 - full)}#`;
  const gap = `#${'.'.repeat(7)}#`;
  return ['#########..', `${gap}..`, `${body}##`, `${body}##`, `${gap}..`, '#########..'];
}
export const batteryPath = (percent: number): string => cells(batteryRows(percent), 1, '#', 0, 2);
