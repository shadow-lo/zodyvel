// Dock'un kışlık karı (24.12.2026). Köşedeki kar sabittir: bir kez çizilir, yağan kar onu büyütmez, kaymaz.
// Yağış yalnız fare Dock'a gelince DOCK_SNOW_MS sürer, yavaşlayıp durur; son kare kalır. Tuvalleri DockSnow.svelte kurar.
import { SnowClock } from '../island/pixel-snow';
import type { Side } from './pixel-dock';

export const DOCK_SNOW_MS = 8000;
/** Bir ucun kar alanı (px). */
export const SNOW_W = 240;

/** Köşe karının sütunları, kenardan içeri (kare). */
export function cornerPile(large: boolean): number[] {
  const peak = large ? 10 : 6;
  const out: number[] = [];
  for (let i = 0; ; i++) {
    const n = Math.round(peak * 0.6 - i * 0.5);
    if (n <= 0) return out;
    out.push(n);
  }
}

interface Flake {
  size: number;
  x: number;
  y: number;
  speed: number;
  alpha: number;
  sway: number;
  phase: number;
  pace: number;
}
const SIZES = [2, 2, 2.5, 3];

export class DockFlakes {
  #h: number;
  #cell: number;
  #pile: readonly number[];
  #side: Side;
  #random: () => number;
  #flakes: Flake[];
  #time = 0;

  /** `h`: alanın boyu (px), `cell`: köşe karının karesi (px). */
  constructor(side: Side, large: boolean, h: number, cell: number, random: () => number = Math.random) {
    this.#side = side;
    this.#h = h;
    this.#cell = cell;
    this.#pile = cornerPile(large);
    this.#random = random;
    this.#flakes = Array.from({ length: large ? 17 : 12 }, () => this.#flake(true));
  }

  #flake(anywhere: boolean): Flake {
    const r = this.#random;
    const size = SIZES[Math.floor(r() * SIZES.length)]!;
    return {
      size,
      x: r() * SNOW_W,
      y: anywhere ? r() * (this.#h + 20) - 20 : -10 - r() * 20,
      speed: (9 + size * 4.6) * (0.8 + r() * 0.45),
      alpha: (0.2 + size * 0.075) * (0.75 + r() * 0.35) * 0.75,
      sway: (2 + size * 1.6) * (0.5 + r()),
      phase: r() * 6.28,
      pace: 0.35 + r() * 0.5,
    };
  }

  #at(f: Flake): number {
    return f.x + Math.sin(this.#time * f.pace + f.phase) * f.sway;
  }

  /** Tanenin altındaki köşe karının boyu (px). */
  #ground(x: number): number {
    const from = this.#side === 'left' ? x : SNOW_W - x;
    return (this.#pile[Math.max(0, Math.floor(from / this.#cell))] ?? 0) * this.#cell;
  }

  step(dt: number): void {
    this.#time += dt;
    this.#flakes = this.#flakes.map(f => {
      f.y += f.speed * dt;
      return f.y < this.#h - this.#ground(this.#at(f)) - 2 ? f : this.#flake(false);
    });
  }

  draw(g: CanvasRenderingContext2D): void {
    g.clearRect(0, 0, SNOW_W, this.#h);
    g.fillStyle = '#def3ff';
    for (const f of this.#flakes) {
      const x = this.#at(f);
      if (f.y > this.#h - this.#ground(x)) continue;
      g.globalAlpha = f.alpha;
      g.fillRect(x, f.y, f.size, f.size);
    }
  }
}

/** İki ucun tek zamanlayıcısı. Dock çekilince, gizlenince ve Animasyon Az/Kapalı'da (`live` yanlış) çalışmaz. */
export class SnowShow {
  #runs = new Set<(dt: number) => void>();
  #live = false;
  #asked = false;
  #clock = new SnowClock(
    dt => this.#runs.forEach(run => run(dt)),
    () => this.#live && this.#runs.size > 0,
    DOCK_SNOW_MS,
  );

  get running(): boolean {
    return this.#clock.running;
  }

  add(run: (dt: number) => void): () => void {
    this.#runs.add(run);
    return () => {
      this.#runs.delete(run);
      if (!this.#runs.size) this.#clock.stop();
    };
  }

  /** Dock çekikken gelen fare onu dışarı çıkarır: kar o zaman başlar. */
  set live(on: boolean) {
    this.#live = on;
    if (!on) this.#clock.stop();
    else if (this.#asked) this.#clock.start();
  }

  /** Fare Dock'a geldi. */
  touch = (): void => {
    this.#asked = true;
    this.#clock.touch();
  };
}
