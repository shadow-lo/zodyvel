// Piksel temasının kış rengi (design/piksel-kis, 24.12.2026): yağan kareler, altta biriken ve kayan yığın, karın
// zamanlayıcısı. DOM'a dokunmaz; tuvalleri parts/PixelSnow.svelte kurar.
//
// Yığın sütun başına bir sayıdır. Sol tepe 14, sağ tepe 10 kareye gelince en çok 3 saniye kayar, yarısı eriyip oturur ve
// yeniden birikir. Üst sınır yazılar örtülmesin diye var.

/** 15 kare/sn. */
export const SNOW_STEP_MS = 66;
/** Bu kadar süre dokunulmazsa kar yavaşlar, SNOW_EASE_MS sonra durur. */
export const SNOW_IDLE_MS = 30_000;
export const SNOW_EASE_MS = 2500;
/** Yığının iki tepesinin üst sınırı ve ortada erimeden duran kar (kare). */
export const PEAK = { left: 14, right: 10 } as const;
const MIDDLE = 2;
const FLAKES = 112;
const SLIDE_STEPS = 45;
/** Sekme satırı: arkasında yalnız en küçük kareler görünür, büyükler altında belirir. */
const BAR = { h: 50, fade: 22 } as const;
/** Yığının bir karesi (px) ve yığın tuvalinin boyu (kare). */
const CELL = 3;
export const PILE_ROWS = PEAK.left + 1;

/** Yığın karesinin kenarı: ekran pikseline oturur, %125 ölçekte bulanmaz. */
export const snowCell = (dpr: number): number => Math.round(CELL * dpr) / dpr;

/** Sahnenin ölçüleri; verilmezse adanınki. */
export interface SnowSize {
  flakes: number;
  peak: { readonly left: number; readonly right: number };
  /** Ortada erimeden duran kar (kare). */
  middle: number;
  /** Bu yüksekliğe (px) kadar yalnız en küçük kareler görünür. */
  bar: number;
  /** Yağan karın parlaklığı, 0..1. */
  light: number;
}
const ISLAND: SnowSize = { flakes: FLAKES, peak: PEAK, middle: MIDDLE, bar: BAR.h, light: 1 };

interface Shape {
  /** Kare boyu (px). */
  s: number;
  /** Birkaç kareden oluşan topak: tek kare; yıldız: sırayla gösterilen iki kare. */
  frames?: readonly (readonly string[])[];
}
const shape = (s: number, ...maps: string[]): Shape => ({ s, frames: maps.map(m => m.split(' ')) });
const SHAPES: readonly Shape[] = [
  { s: 2 },
  { s: 2.5 },
  { s: 3 },
  { s: 4 },
  { s: 5 },
  shape(3, '11 11'),
  shape(3, '110 011'),
  shape(3, '010 111 010'),
  shape(2.2, '00100 10101 01110 10101 00100', '10001 01110 01110 01110 10001'),
  shape(2.3, '0001000 0101010 0011100 1111111 0011100 0101010 0001000', '1000001 0101010 0011100 0111110 0011100 0101010 1000001'),
];
/** Hangi şekilden ne sıklıkta: küçükler çok, yıldız seyrek. */
const MIX = [0, 0, 0, 0, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 4, 4, 5, 6, 7, 0, 0, 0, 1, 1, 1, 2, 2, 3, 3, 4, 6, 8, 9];

interface Flake {
  shape: Shape;
  x: number;
  y: number;
  speed: number;
  alpha: number;
  sway: number;
  phase: number;
  pace: number;
}

export class SnowScene {
  readonly cols: number;
  /** Sütun başına kare. */
  readonly heights: Int16Array;
  /** Yığının oturduğu alt kenar (px): sekme değişince adanın boyuyla değişir. */
  floor: number;
  #w: number;
  #cell: number;
  #random: () => number;
  #flakes: Flake[] = [];
  #time = 0;
  /** Kaymanın kalan adımları. */
  #slide = { left: 0, right: 0 };
  #size: SnowSize;

  /** `heights`: önceki açılıştan kalan yığın; sütun sayısı tutmuyorsa yarım boydan başlanır. */
  constructor(w: number, floor: number, cell: number, heights: Int16Array | null = null, random: () => number = Math.random, size: SnowSize = ISLAND) {
    this.#size = size;
    this.#w = w;
    this.#cell = cell;
    this.#random = random;
    this.floor = floor;
    this.cols = Math.floor(w / cell);
    this.heights = heights?.length === this.cols ? heights : this.#initial();
    for (let i = 0; i < size.flakes; i++) this.#flakes.push(this.#flake(true));
  }

  /** Yığın tuvalinin boyu (kare). */
  get rows(): number {
    return this.#size.peak.left + 1;
  }

  get sliding(): boolean {
    return this.#slide.left > 0 || this.#slide.right > 0;
  }

  /** Sütunun üst sınırı. */
  limit(x: number): number {
    return x < this.cols / 2 ? this.#size.peak.left : this.#size.peak.right;
  }

  /** Yakın kenara uzaklık (sütun). */
  #edge(x: number): number {
    return Math.min(x, this.cols - 1 - x);
  }

  #initial(): Int16Array {
    const h = new Int16Array(this.cols);
    for (let x = 0; x < h.length; x++) {
      const base = 1 + (Math.sin(x * 0.21) + Math.sin(x * 0.083 + 2) > 0.9 ? 1 : 0);
      h[x] = Math.max(base, Math.round(this.limit(x) * 0.6 - this.#edge(x) * 0.5));
    }
    return h;
  }

  #flake(anywhere: boolean): Flake {
    const r = this.#random;
    const shape = SHAPES[MIX[Math.floor(r() * MIX.length)]!]!;
    const size = shape.frames ? 5 : shape.s;
    return {
      shape,
      x: r() * this.#w,
      y: anywhere ? r() * (this.floor + 20) - 20 : -10 - r() * 20,
      speed: (9 + size * 4.6) * (0.8 + r() * 0.45),
      alpha: Math.min(0.62, 0.2 + size * 0.075) * (0.75 + r() * 0.35),
      sway: (2 + size * 1.6) * (0.5 + r()),
      phase: r() * 6.28,
      pace: 0.35 + r() * 0.5,
    };
  }

  #at(f: Flake): number {
    return f.x + Math.sin(this.#time * f.pace + f.phase) * f.sway;
  }

  step(dt: number): void {
    this.#time += dt;
    const h = this.heights;
    this.#flakes.forEach((f, i) => {
      f.y += f.speed * dt;
      const x = this.#at(f);
      const col = Math.max(0, Math.min(this.cols - 1, Math.floor(x / this.#cell)));
      if (f.y < this.floor - h[col]! * this.#cell - 2) return;
      this.#land(col, f.shape.frames || f.shape.s > 3 ? 2 : 1);
      this.#flakes[i] = this.#flake(false);
    });
    this.#settle();
  }

  /** Kar konunca sütun yükselir; kenara yakın düşen kar tepeye savrulur. */
  #land(col: number, count: number): void {
    const r = this.#random;
    const last = this.cols - 1;
    if (this.#edge(col) < this.#size.peak.left * 3.2) {
      count += 2;
      const off = Math.floor(Math.abs(r() + r() - 1) * this.limit(col) * 0.7);
      col = col < this.cols / 2 ? off : last - off;
    } else if (this.heights[col]! > this.#size.middle) return;
    while (count--) this.heights[Math.max(0, Math.min(last, col + Math.floor(r() * 3) - 1))]!++;
  }

  #settle(): void {
    const h = this.heights;
    const r = this.#random;
    for (let x = 0; x < h.length; x++) h[x] = Math.min(h[x]!, this.limit(x));
    this.#side('left');
    this.#side('right');
    for (let k = 0; k < 3; k++) {
      const x = Math.floor(r() * h.length);
      if (this.#edge(x) > this.#size.peak.left * 1.6 && h[x]! > this.#size.middle) h[x]!--;
    }
    // Kayan kar komşu sütunu sınırın üstüne çıkarmış olabilir.
    for (let x = 0; x < h.length; x++) h[x] = Math.min(h[x]!, this.limit(x));
  }

  /** Bir tepe: kendi eğiminde durur; sınıra gelince kareler yokuş aşağı gider ve erir. */
  #side(side: 'left' | 'right'): void {
    const h = this.heights;
    const r = this.#random;
    const start = side === 'left' ? 0 : this.cols - 1;
    /** Ortaya doğru bir sütun. */
    const inward = side === 'left' ? 1 : -1;
    const { peak, middle } = this.#size;
    const limit = peak[side];
    const reach = Math.min(this.cols >> 1, peak.left * 4);
    let top = 0;
    for (let i = 0; i < Math.min(limit, reach); i++) top = Math.max(top, h[start + inward * i]!);
    if (this.#slide[side]) this.#slide[side] = top <= limit / 2 ? 0 : this.#slide[side] - 1;
    else if (top >= limit) this.#slide[side] = SLIDE_STEPS;
    const sliding = this.#slide[side] > 0;
    const move = (from: number, to: number) => {
      h[from]!--;
      h[to]!++;
    };
    for (let i = reach - 4; i >= 0; i--) {
      const a = start + inward * i;
      const far = a + inward * 3;
      const next = a + inward;
      const back = a - inward;
      if (sliding && h[a]! - h[far]! >= 2 && r() < 0.6) move(a, far);
      if (h[a]! - h[next]! >= 2 && (sliding || r() < 0.7)) move(a, next);
      if (i && h[a]! - h[back]! >= 2) move(a, back);
    }
    if (!sliding) return;
    for (let k = 0; k < limit * 0.5; k++) {
      const a = start + inward * Math.floor(r() * reach);
      if (h[a]! > middle) h[a]!--;
    }
  }

  drawFlakes(g: CanvasRenderingContext2D, h: number): void {
    g.clearRect(0, 0, this.#w, h);
    g.fillStyle = '#def3ff';
    for (const f of this.#flakes) {
      const { s, frames } = f.shape;
      const near = s > 2.5 || frames ? Math.max(0, Math.min(1, (f.y - this.#size.bar) / BAR.fade)) : 1;
      if (!near || f.y > this.floor) continue;
      g.globalAlpha = f.alpha * near * this.#size.light;
      const x = this.#at(f);
      if (!frames) {
        g.fillRect(x, f.y, s, s);
        continue;
      }
      frames[Math.floor(this.#time * 0.9 + f.phase) % frames.length]!.forEach((row, j) => {
        for (let i = 0; i < row.length; i++) if (row[i] === '1') g.fillRect(x + i * s, f.y + j * s, s * 0.84, s * 0.84);
      });
    }
  }
}

/** Yığını çizer: yalnız boyu değişen sütun. En üst kare beyaz, aşağı doğru buz mavisi. */
export function pilePainter(g: CanvasRenderingContext2D, scene: SnowScene, cell: number): () => void {
  const drawn = new Int16Array(scene.cols).fill(-1);
  const side = cell * 0.86;
  const rows = scene.rows;
  return () => {
    for (let x = 0; x < drawn.length; x++) {
      const n = scene.heights[x]!;
      if (n === drawn[x]) continue;
      drawn[x] = n;
      g.clearRect(x * cell, 0, cell, rows * cell);
      for (let i = 0; i < n; i++) {
        g.globalAlpha = i < 2 ? 0.96 : 0.86;
        g.fillStyle = i === 0 ? '#f6fcff' : i === 1 ? '#d9f0fc' : i < 4 ? '#b4dcf2' : '#8cc3e2';
        g.fillRect(x * cell, (rows - n + i) * cell, side, side);
      }
    }
  };
}

/** Karın tek zamanlayıcısı. `live` yanlışa dönünce ve dokunulmadan `idle` + SNOW_EASE_MS geçince kapanır. */
export class SnowClock {
  #run: (dt: number) => void;
  #live: () => boolean;
  #idle: number;
  #timer: ReturnType<typeof setInterval> | undefined;
  #last = 0;
  #touched = performance.now();

  constructor(run: (dt: number) => void, live: () => boolean, idle = SNOW_IDLE_MS) {
    this.#run = run;
    this.#live = live;
    this.#idle = idle;
  }

  get running(): boolean {
    return this.#timer !== undefined;
  }

  start(): void {
    if (this.running || !this.#live() || performance.now() - this.#touched >= this.#idle) return;
    this.#last = performance.now();
    this.#timer = setInterval(this.#tick, SNOW_STEP_MS);
  }

  stop(): void {
    clearInterval(this.#timer);
    this.#timer = undefined;
  }

  /** Fare ya da tuş: süre baştan başlar, durmuşsa kar yeniden yağar. */
  touch = (): void => {
    this.#touched = performance.now();
    this.start();
  };

  #tick = () => {
    const now = performance.now();
    const pace = Math.min(1, 1 - (now - this.#touched - this.#idle) / SNOW_EASE_MS);
    if (pace <= 0 || !this.#live()) return this.stop();
    const dt = Math.min(0.1, (now - this.#last) / 1000) * pace;
    this.#last = now;
    this.#run(dt);
  };
}
