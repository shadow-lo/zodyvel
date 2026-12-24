// Başlat menüsünün Piksel görünümü: haritalar tam, stiller yalnız Piksel'de, kar alçak kalır ve durur.
import { readFileSync } from 'node:fs';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { digits, iconRows, led, PIXEL_ICONS } from '../src/lib/pixel';
import { groundCells } from '../src/island/pixel-ground';
import { SNOW_EASE_MS, SnowClock, SnowScene } from '../src/island/pixel-snow';
import { drawnSize, ledText, START_PIXELS, START_SNOW_IDLE_MS, startSnow, WX_PIXELS } from '../src/start/pixel-start';

const read = (path: string) => readFileSync(new URL(`../${path}`, import.meta.url), 'utf8');

describe('Başlat simgeleri ve rakamları', () => {
  it('her simgenin ve havanın kare haritası var', () => {
    for (const icon of [...Object.values(START_PIXELS).map(p => p[0]), ...Object.values(WX_PIXELS)]) {
      const rows = iconRows(icon);
      expect(PIXEL_ICONS, icon).toContain(icon);
      const n = rows[0]!.length;
      expect([7, 11], icon).toContain(n);
      expect(rows.length, icon).toBeLessThanOrEqual(n);
      for (const r of rows) expect(r.length, icon).toBe(n);
      expect(rows.join(''), icon).toMatch(/[^.]/);
    }
    for (const [, color] of Object.values(START_PIXELS)) expect(color).toMatch(/^(#[0-9a-f]{6})?$/);
  });

  it('kareler tam piksele oturur', () => {
    for (const size of [14, 16, 18, 20, 22, 26, 30, 44]) expect(drawnSize(11, size) % 22, String(size)).toBe(0);
    expect(drawnSize(7, 12)).toBe(11);
    expect(drawnSize(7, 16)).toBe(14);
  });

  it('yüzde, derece ve eksi yalnız Başlatta; ada ve Dock eskisi gibi', () => {
    for (const text of ['%38', '9°', '-4°']) {
      expect(digits(text), text).toBeNull();
      expect(led(true, text), text).toEqual({});
      expect(ledText(true, text), text).toHaveProperty('style');
      expect(ledText(false, text), text).toEqual({});
    }
    expect(ledText(true, '3 iş')).toEqual({});
  });
});

describe('Başlat stilleri', () => {
  const css = read('src/start/pixel-start.css').replace(/\/\*[\s\S]*?\*\//g, '');

  it('her kural Piksel teması ve .px-start altında; süren hareket yok', () => {
    const selectors = [...css.replace(/@keyframes[^{]+\{(?:[^{}]*\{[^}]*\})+\s*\}/g, '').matchAll(/([^{}]+)\{/g)].flatMap(m => m[1]!.trim().split(/,\n/));
    expect(selectors.length).toBeGreaterThan(30);
    for (const s of selectors) expect(s.trim()).toMatch(/^\[data-theme='pixel'\] \.px-start\b/);
    expect(css).not.toContain('infinite');
    expect(css).not.toMatch(/:is\((?:[^()]|\([^()]*\))*::/);
  });

  it('kare hareketi yalnız yer değiştirir', () => {
    const frames = /@keyframes px-hop \{((?:[^{}]*\{[^}]*\})+)\s*\}/.exec(css)![1]!;
    expect([...frames.matchAll(/([a-z-]+):/g)].map(m => m[1])).toEqual(['translate', 'translate']);
  });

  it('görünüm yalnız Başlat paketinde', () => {
    for (const main of ['settings', 'dock', 'widgets', 'ask']) expect(read(`src/${main}/main.ts`), main).not.toContain('pixel-start');
  });
});

describe('Başlat zemini ve karı', () => {
  afterEach(() => vi.useRealTimers());

  it('zemin her açılışta aynı', () => {
    const run = () => {
      const out: number[] = [];
      groundCells(820, 560, (_x, _y, a) => out.push(a));
      return out;
    };
    expect(run()).toEqual(run());
  });

  it('yığın iki görünümde de alçak kalır', () => {
    for (const look of ['island', 'band'] as const) {
      let n = 1;
      const random = () => (n = (n * 16807) % 2147483647) / 2147483647;
      const scene = new SnowScene(820, 560, 3, null, random, startSnow(look));
      expect(scene.rows).toBe(10);
      for (let i = 0; i < 6000; i++) scene.step(0.066);
      scene.heights.forEach((h, x) => {
        expect(h).toBeGreaterThanOrEqual(0);
        expect(h).toBeLessThanOrEqual(x < scene.cols / 2 ? 9 : 6);
      });
    }
  });

  it('dokunulmayınca durur, dokununca sürer, menü kapanınca hemen durur', () => {
    vi.useFakeTimers();
    let live = true;
    let steps = 0;
    const clock = new SnowClock(() => steps++, () => live, START_SNOW_IDLE_MS);
    clock.start();
    vi.advanceTimersByTime(START_SNOW_IDLE_MS);
    expect(clock.running).toBe(true);
    vi.advanceTimersByTime(SNOW_EASE_MS + 200);
    expect(clock.running).toBe(false);
    const seen = steps;
    vi.advanceTimersByTime(60_000);
    expect(steps).toBe(seen);
    expect(vi.getTimerCount()).toBe(0);
    clock.touch();
    expect(clock.running).toBe(true);
    live = false;
    vi.advanceTimersByTime(200);
    expect(clock.running).toBe(false);
    expect(vi.getTimerCount()).toBe(0);
  });
});
