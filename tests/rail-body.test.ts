// Çentikteki rayın gövdesi ve yerleşimi: yerel çıkıntı hiçbir karede görünmez, çizilen her yer bildirilen kutuların
// içindedir, yarıda kesilen hareket sıçramaz.
import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { block, boxes, CARD, cardAt, cellTop, moving, NUB, NUB_HEIGHT, nubZone, PANEL_W, panelHeight, panelZone, RAIL, railHeight, railZone, ringUnder, type Block, type Zone } from '../src/widgets/rail/layout';
import { BLACK_PIECES, Body, cardSeed, cardShape, CLOSE, frames, MOVE, nubShape, PANEL_MOVE, panelShape, pieces, railShape, settle, type Shape, type Spring } from '../src/widgets/rail/spring';

const ROOM = { top: 18, bottom: 1062 };
const CELL = 88;
const CENTERS = [46, 120, 540, 1000, 1034];
const rails = (count: number, center: number) => block({ ...ROOM, center }, railHeight(count, CELL));

/** Siyah gövde bu noktayı örtüyor mu (`d` kenardan uzaklık); pay yarım piksel. */
function covers(s: Shape, d: number, y: number): boolean {
  const e = 0.5;
  const [top, bottom] = [s.y, s.y + s.h];
  if (d <= s.w + e && y >= top - e && y <= bottom + e) {
    const cy = Math.min(Math.max(y, top + s.r), bottom - s.r);
    return d <= s.w - s.r + e || Math.hypot(d - (s.w - s.r), y - cy) <= s.r + e;
  }
  // Omuz: kenarla gövde arasındaki içbükey köşe.
  const away = Math.max(top - y, y - bottom);
  return away <= s.q + e && d <= s.q + e && Math.hypot(s.q - d, s.q - away) >= s.q - e;
}
/** Çıkıntının dış çizgisi (Rust `notch.rs`). */
function nubOutline(center: number): [number, number][] {
  const out: [number, number][] = [[0.5, center], [NUB.w, center]];
  for (let i = 0; i <= 8; i++) {
    const a = (i / 8) * (Math.PI / 2);
    for (const m of [-1, 1]) {
      out.push([NUB.w - NUB.r + NUB.r * Math.cos(a), center + m * (NUB.h / 2 - NUB.r + NUB.r * Math.sin(a))]);
      out.push([NUB.q - NUB.q * Math.sin(a), center + m * (NUB.h / 2 + NUB.q - NUB.q * Math.cos(a))]);
    }
  }
  return out;
}
/** Bu karede çizilen dikdörtgenler: d0, d1, y0, y1. */
function drawn(s: Shape): [number, number, number, number][] {
  const inner = Math.min(s.w, RAIL);
  const out: [number, number, number, number][] = [[0, s.w, s.y, s.y + s.h], [0, Math.min(s.q, s.w), s.y - s.q, s.y + s.h + s.q]];
  if (s.tw > 0.5) out.push([inner, inner + s.tw, s.ty, s.ty + s.th]);
  if (s.tw > 0.5 && s.a > 0.02) out.push([inner, inner + 16 * s.a, s.ty - 16 * s.a, s.ty]);
  if (s.tw > 0.5 && s.c > 0.02) out.push([inner, inner + 16 * s.c, s.ty + s.th, s.ty + s.th + 16 * s.c]);
  if (s.gs > 0.02) out.push([inner / 2 - 20 * s.gs, inner / 2 + 20 * s.gs, s.gy - 20 * s.gs, s.gy + 20 * s.gs]);
  return out;
}
function outside(s: Shape, zone: Zone): string[] {
  const list = boxes(zone, 'left', 450);
  const inside = (d: number, y: number) => list.some(([x, top, w, h]) => d >= x - 0.6 && d <= x + w + 0.6 && y >= top - 0.6 && y <= top + h + 0.6);
  return drawn(s).flatMap(([d0, d1, y0, y1]) => {
    const miss: string[] = [];
    for (let i = 0; i <= 8; i++) for (let j = 0; j <= 8; j++) {
      const [d, y] = [d0 + ((d1 - d0) * i) / 8, y0 + ((y1 - y0) * j) / 8];
      if (d >= 0 && !inside(d, y)) miss.push(`${d.toFixed(1)},${y.toFixed(1)}`);
    }
    return miss;
  });
}

/** Rail.svelte'nin yaptığı gibi yürütür: her adım öncekinin `cut` saniyesinde başlar, alan birikir. */
class Run {
  body: Body;
  zone: Zone;
  problems: string[] = [];
  constructor(readonly center: number) {
    this.body = new Body(nubShape(center));
    this.zone = nubZone(center);
  }
  go(goal: Partial<Shape>, spring: Spring, next: Zone, cut: number): this {
    const time = settle(spring);
    this.zone = moving(this.zone, next);
    for (let i = 0; i <= 60; i++) {
      const t = (Math.min(cut, time) * i) / 60;
      const s = this.body.shape(t);
      const miss = outside(s, this.zone);
      if (miss.length) this.problems.push(`kutu dışı ${miss[0]} (t=${t.toFixed(3)})`);
      const bare = nubOutline(this.center).find(([d, y]) => !covers(s, d, y));
      if (bare) this.problems.push(`çıkıntı göründü ${bare.map(n => n.toFixed(1)).join()} (t=${t.toFixed(3)})`);
    }
    if (cut >= time) this.zone = next;
    return this;
  }
  aim(goal: Partial<Shape>, spring: Spring, next: Zone, before: number, cut: number): this {
    this.body.aim(goal, spring, before);
    return this.go(goal, spring, next, cut);
  }
}

describe('yerleşim', () => {
  it('kapalı çıkıntının ölçüleri Rust ile aynı', () => {
    const rust = readFileSync('src-tauri/src/widgets/notch.rs', 'utf8');
    const n = (re: RegExp) => Number(re.exec(rust)?.[1]);
    expect([n(/NUB: Body = Body \{ w: ([\d.]+)/), n(/NUB: Body = .*radius: ([\d.]+)/), n(/NUB: Body = .*shoulder: ([\d.]+)/), n(/const NUB_H: f64 = ([\d.]+)/), n(/const DOT_AT: f64 = ([\d.]+)/)]).toEqual([NUB.w, NUB.r, NUB.q, NUB_HEIGHT, NUB.w / 2]);
  });

  it('ray ve panel ekranda kalır, çıkıntıyı örter, dişli sığmazsa üste geçer', () => {
    for (const center of CENTERS) {
      for (const h of [railHeight(1, 76), railHeight(3, CELL), panelHeight(3, true), panelHeight(3, true, 2)]) {
        const b = block({ ...ROOM, center }, h);
        expect(b.y).toBeLessThanOrEqual(center - NUB.h / 2);
        expect(b.y + b.h).toBeGreaterThanOrEqual(center + NUB.h / 2);
        expect(Math.min(b.y, b.gear - 20)).toBeGreaterThanOrEqual(0);
        expect(Math.max(b.y + b.h, b.gear + 20)).toBeLessThanOrEqual(ROOM.bottom + 18);
      }
    }
    expect(rails(3, 540).up).toBe(false);
    expect(rails(3, 1034).up).toBe(true);
  });

  it('kart halkasına hizalı: ilkinde üste, sonuncuda alta yaslı, ortada bağlantı iki yanda', () => {
    const rail = rails(3, 540);
    expect(cardAt(rail, 0, 3, CELL)).toEqual({ y: rail.y, h: CARD.h, above: false, below: true });
    expect(cardAt(rail, 2, 3, CELL)).toEqual({ y: rail.y + rail.h - CARD.h, h: CARD.h, above: true, below: false });
    const mid = cardAt(rail, 1, 3, CELL);
    expect([mid.above, mid.below, mid.y + mid.h / 2]).toEqual([true, true, cellTop(rail, 1, CELL) + CELL / 2]);
    const one = rails(1, 540);
    expect(cardAt(one, 0, 1, CELL)).toEqual({ y: one.y, h: one.h, above: false, below: false });
  });

  it('fare: her halka kendi hücresinde, dişlinin üstünde kart değişmez', () => {
    const rail = rails(3, 540);
    const at = (d: number, y: number) => ringUnder(rail, 3, CELL, d, y);
    expect([0, 1, 2].map(i => at(32, cellTop(rail, i, CELL) + 44))).toEqual([0, 1, 2]);
    expect([at(2, rail.y - 10), at(32, rail.gear), at(RAIL + 5, rail.y + 50), at(32, rail.y - 40)]).toEqual([0, null, null, null]);
  });

  it('kutular sağda pencerenin sağına, solda soluna yaslı', () => {
    const zone = railZone(rails(3, 540), null);
    expect(boxes(zone, 'right', 450)[0]![0]).toBe(450 - RAIL);
    expect(boxes(zone, 'left', 450)[0]![0]).toBe(0);
    expect(boxes(panelZone(rails(3, 540)), 'right', 450)).toHaveLength(2);
  });
});

describe('gövde', () => {
  it('kapalı biçim çıkıntının aynısı', () => {
    for (const center of CENTERS) {
      const s = new Body(nubShape(center)).shape(0);
      expect([s.w, s.r, s.q, s.y, s.y + s.h, s.ds, s.gs, s.tw]).toEqual([NUB.w, NUB.r, NUB.q, center - NUB.h / 2, center + NUB.h / 2, 1, 0, 0]);
      expect(pieces(s, 'right', center).dot).toBe(`translate(-7.00px,${center.toFixed(2)}px) scale(1.0000,1.0000)`);
      expect(pieces(s, 'left', center).dot).toBe(`translate(7.00px,${center.toFixed(2)}px) scale(1.0000,1.0000)`);
    }
  });

  it('açılış, kart, panel ve kapanışta çıkıntı görünmez, çizim kutuların dışına çıkmaz', () => {
    for (const center of CENTERS) {
      for (const count of [1, 2, 3]) {
        const rail = rails(count, center);
        const panel: Block = block({ ...ROOM, center }, panelHeight(3, true));
        const card = cardAt(rail, count - 1, count, CELL);
        const full = 9;
        const run = new Run(center).aim(railShape(rail), MOVE, railZone(rail, null), 0, full);
        run.body.put(cardSeed(card));
        run.aim(cardShape(card), MOVE, railZone(rail, card), full, full).aim(panelShape(panel), PANEL_MOVE, panelZone(panel), full, full);
        run.aim(railShape(rail), PANEL_MOVE, railZone(rail, null), full, full).aim(nubShape(center), CLOSE, nubZone(center), full, full);
        expect(run.problems, `${center} ${count}`).toEqual([]);
      }
    }
  });

  it('yarıda kesilen hareketler de öyle', () => {
    for (const center of [46, 540, 1034]) {
      const rail = rails(3, center);
      const panel = block({ ...ROOM, center }, panelHeight(3, true));
      for (const cut of [0.04, 0.09, 0.16, 0.28]) {
        const run = new Run(center).aim(railShape(rail), MOVE, railZone(rail, null), 0, cut);
        for (const i of [0, 2, 1]) {
          const card = cardAt(rail, i, 3, CELL);
          if (run.body.shape(cut).tw < 2) run.body.put(cardSeed(card));
          run.aim(cardShape(card), MOVE, railZone(rail, card), cut, cut);
        }
        run.aim(panelShape(panel), PANEL_MOVE, panelZone(panel), cut, cut).aim(railShape(rail), PANEL_MOVE, railZone(rail, null), cut, cut);
        run.aim(nubShape(center), CLOSE, nubZone(center), cut, cut).aim(railShape(rail), MOVE, railZone(rail, null), cut, cut).aim(nubShape(center), CLOSE, nubZone(center), cut, 9);
        expect(run.problems, `${center} ${cut}`).toEqual([]);
      }
    }
  });

  it('yarıda kesilince yer de hız da sürer', () => {
    const [center, dt] = [540, 1e-5];
    const body = new Body(nubShape(center));
    body.aim(railShape(rails(3, center)), MOVE, 0);
    const [a, b] = [body.shape(0.08), body.shape(0.08 + dt)];
    body.aim(nubShape(center), CLOSE, 0.08);
    const [c, d] = [body.shape(0), body.shape(dt)];
    for (const k of ['w', 'h', 'y', 'r', 'gy'] as const) {
      expect(c[k]).toBeCloseTo(a[k], 6);
      expect((d[k] - c[k]) / dt).toBeCloseTo((b[k] - a[k]) / dt, 0);
    }
  });

  it('hareketsizken doğrudan yerine geçer, kareler hedefte biter', () => {
    const rail = rails(3, 540);
    const body = new Body(nubShape(540));
    body.aim(railShape(rail), MOVE, 0, true);
    expect(body.shape(0)).toEqual(body.goal);
    const moved = new Body(nubShape(540));
    moved.aim(railShape(rail), MOVE, 0);
    const { offsets, steps } = frames(moved, settle(MOVE), s => pieces(s, 'right', 540));
    expect([offsets[0], offsets.at(-1), offsets.length]).toEqual([0, 1, steps.length]);
    expect(offsets.every((o, i) => i === 0 || o > offsets[i - 1]!)).toBe(true);
    const near = (k: 'wide' | 'rings' | 'gear') => steps.at(-1)![k].match(/-?[\d.]+/g)!.map(Number);
    const goal = pieces(moved.goal, 'right', 540);
    for (const k of ['wide', 'rings', 'gear'] as const) near(k).forEach((n, i) => expect(Math.abs(n - Number(goal[k].match(/-?[\d.]+/g)![i]))).toBeLessThan(0.2));
  });

  it('köşeler yalnız eşit ölçeklenir, panel kendi eninde durur', () => {
    const panel = block({ ...ROOM, center: 540 }, panelHeight(3, true));
    const body = new Body(nubShape(540));
    body.aim(panelShape(panel), PANEL_MOVE, 0);
    for (const t of [0, 0.05, 0.2, 0.8]) {
      const at = pieces(body.shape(t), 'right', 540);
      for (const k of BLACK_PIECES.filter(k => !/wide|tall/.test(k))) {
        const [, x, y] = /scale\(([\d.]+),([\d.]+)\)/.exec(at[k])!;
        expect(x, k).toBe(y);
      }
    }
    expect(body.goal.w).toBe(PANEL_W);
    expect(pieces(body.goal, 'right', 540).panel).toBe(`translate(0.00px,${panel.y.toFixed(2)}px) scale(1.0000,1.0000)`);
  });
});
