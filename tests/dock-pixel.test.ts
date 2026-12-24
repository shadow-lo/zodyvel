import { readFileSync } from 'node:fs';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { cornerPile, DOCK_SNOW_MS, DockFlakes, SNOW_W, SnowShow } from '../src/dock/dock-snow';
import { DOCK_THEMES, dockLook, STRIP, stripCells, TILE_SNOW } from '../src/dock/pixel-dock';
import { SNOW_EASE_MS } from '../src/island/pixel-snow';

const read = (path: string) => readFileSync(new URL(`../${path}`, import.meta.url), 'utf8');

describe('Dock teması', () => {
  it('seçenekler Rust listesiyle aynı', () => {
    const rust = /const DOCK_THEMES: \[&str; \d+\] = \[([^\]]+)\]/.exec(read('src-tauri/src/dock/mod.rs'))![1]!;
    expect([...rust.matchAll(/"([^"]+)"/g)].map(m => m[1])).toEqual([...DOCK_THEMES]);
  });

  it('adayla aynı: Piksel adada Piksel, diğerlerinde bugünkü; sade ve Piksel adadan bağımsız', () => {
    expect(dockLook('same', 'pixel')).toEqual({ layout: 'pixel', pixel: true });
    expect(dockLook(undefined, 'tabs')).toEqual({ layout: 'tabs', pixel: false });
    expect(dockLook('plain', 'pixel')).toEqual({ layout: 'pixel', pixel: false });
    expect(dockLook('pixel', 'tabs')).toEqual({ layout: 'pixel', pixel: true });
  });

  it('stiller yalnız Piksel Dock’ta geçerli', () => {
    const css = read('src/dock/pixel-dock.css').replace(/\/\*[\s\S]*?\*\//g, '');
    for (const m of css.matchAll(/([^{}]+)\{/g)) {
      const at = m[1]!.trim();
      if (!at.startsWith('@')) expect(at).toMatch(/^\.dk\.pixel/);
    }
    expect(css).not.toMatch(/animation|@keyframes/);
  });
});

describe('Dock zemini', () => {
  it('kareler resmin içinde, köşeye yakın parlak, iç kenarda sönük', () => {
    for (const side of ['left', 'right'] as const) {
      let inner = 0;
      let corner = 0;
      stripCells(side, (x, y, a) => {
        expect(x).toBeGreaterThanOrEqual(0);
        expect(x + 3).toBeLessThanOrEqual(STRIP.w);
        const from = side === 'left' ? x : STRIP.w - x;
        if (from > 280) inner = Math.max(inner, a);
        if (from < 40) corner = Math.max(corner, a);
      });
      expect(inner).toBeLessThan(0.01);
      expect(corner).toBeGreaterThan(0.2);
    }
    expect(TILE_SNOW).toHaveLength(2);
  });
});

describe('Dock karı', () => {
  beforeEach(() => void vi.useFakeTimers({ toFake: ['setInterval', 'clearInterval', 'performance'] }));
  afterEach(() => void vi.useRealTimers());

  it('fare gelmeden yağmaz; gelince 8 saniye yağar, yavaşlar, durur', () => {
    const show = new SnowShow();
    const run = vi.fn();
    show.add(run);
    show.live = true;
    expect(show.running).toBe(false);
    show.touch();
    expect(show.running).toBe(true);
    vi.advanceTimersByTime(DOCK_SNOW_MS);
    expect(show.running).toBe(true);
    vi.advanceTimersByTime(SNOW_EASE_MS + 200);
    expect(show.running).toBe(false);
    expect(vi.getTimerCount()).toBe(0);
    expect(run).toHaveBeenCalled();
  });

  it('Dock çekilince, uçlar kalkınca ve Animasyon Az/Kapalı’da zamanlayıcı yok', () => {
    const show = new SnowShow();
    const drop = show.add(() => {});
    show.touch();
    expect(show.running).toBe(false);
    // Çekikken gelen fare Dock'u çıkarır: kar o zaman başlar.
    show.live = true;
    expect(show.running).toBe(true);
    show.live = false;
    expect(show.running).toBe(false);
    show.live = true;
    drop();
    expect(show.running).toBe(false);
    show.touch();
    expect(show.running).toBe(false);
  });

  it('köşe karı sabit: yağış onu değiştirmez, taneler alanda kalır', () => {
    for (const large of [true, false]) {
      const pile = cornerPile(large);
      expect(pile[0]).toBe(large ? 6 : 4);
      expect([...pile].sort((a, b) => b - a)).toEqual(pile);
      const flakes = new DockFlakes('left', large, large ? 74 : 46, 3);
      for (let i = 0; i < 500; i++) flakes.step(0.066);
      expect(cornerPile(large)).toEqual(pile);
      const drawn: number[] = [];
      flakes.draw({ clearRect() {}, fillRect: (x: number, y: number) => drawn.push(x, y) } as unknown as CanvasRenderingContext2D);
      expect(drawn.length).toBeGreaterThan(0);
      drawn.forEach((v, i) => expect(v).toBeLessThan(i % 2 ? (large ? 74 : 46) : SNOW_W + 20));
    }
  });
});
