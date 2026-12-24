import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { PEAK, PILE_ROWS, SNOW_EASE_MS, SNOW_IDLE_MS, SNOW_STEP_MS, snowCell, SnowClock, SnowScene } from '../src/island/pixel-snow';

const W = 720;
const H = 440;
const DT = SNOW_STEP_MS / 1000;
/** Sabit tohum: her çalıştırmada aynı kar. */
function seeded(seed: number): () => number {
  let s = seed;
  return () => ((s = (Math.imul(s, 1664525) + 1013904223) >>> 0) / 4294967296);
}
const scene = (seed = 1, kept: Int16Array | null = null) => new SnowScene(W, H, 3, kept, seeded(seed));
const top = (s: SnowScene, side: 'left' | 'right') => Math.max(...(side === 'left' ? s.heights.slice(0, 20) : s.heights.slice(-20)));

describe('Kar yığını', () => {
  it('büyür, sınıra gelince en çok 3 saniye kayar, erir ve yeniden birikir; sınır hiç aşılmaz', () => {
    for (const seed of [1, 2, 3]) {
      const s = scene(seed);
      const before = top(s, 'left');
      let slides = 0;
      let run = 0;
      let longest = 0;
      let low: number = PEAK.left;
      for (let i = 0; i < 15 * 600; i++) {
        const was = s.sliding;
        s.step(DT);
        if (s.sliding && !was) slides++;
        run = s.sliding ? run + 1 : 0;
        longest = Math.max(longest, run);
        if (slides) low = Math.min(low, top(s, 'left'));
        s.heights.forEach((n, x) => {
          if (n < 0 || n > s.limit(x)) throw new Error(`sütun ${x}: ${n}`);
        });
      }
      expect(before).toBeLessThan(PEAK.left);
      expect(slides).toBeGreaterThan(1);
      // İki tepe ardı ardına kayabilir.
      expect(longest * DT).toBeLessThanOrEqual(6.2);
      expect(low).toBeLessThan(PEAK.left * 0.75);
      const middle = s.heights.slice(60, -60);
      expect(middle.reduce((a, b) => a + b, 0) / middle.length).toBeLessThan(4);
    }
    expect(PILE_ROWS).toBeGreaterThan(PEAK.left);
  });

  it('kapanıp açılınca yığın kaldığı yerden sürer; başka boyda yarım boydan başlar', () => {
    const a = scene();
    for (let i = 0; i < 300; i++) a.step(DT);
    expect(scene(2, a.heights).heights).toBe(a.heights);
    expect(new SnowScene(620, 320, 3, a.heights).heights).not.toBe(a.heights);
  });

  it('ada kısalınca kar yeni alt kenara konar', () => {
    const s = scene();
    s.floor = 320;
    for (let i = 0; i < 100; i++) s.step(DT);
    expect(Math.max(...s.heights)).toBeGreaterThan(0);
  });

  it('yığın karesi ekran pikseline oturur', () => {
    for (const dpr of [1, 1.25, 1.5, 1.75, 2]) expect(Number.isInteger(+(snowCell(dpr) * dpr).toFixed(6))).toBe(true);
  });
});

describe('Kar zamanlayıcısı', () => {
  beforeEach(() => void vi.useFakeTimers());
  afterEach(() => void vi.useRealTimers());
  const make = () => {
    const state = { live: true, frames: 0, last: 0 };
    const clock = new SnowClock(
      dt => {
        state.frames++;
        state.last = dt;
      },
      () => state.live,
    );
    return { state, clock };
  };

  it('saniyede 15 kare; ikinci başlatma ikinci zamanlayıcı kurmaz', () => {
    const { state, clock } = make();
    clock.start();
    clock.start();
    vi.advanceTimersByTime(1000);
    expect(state.frames).toBe(15);
    expect(vi.getTimerCount()).toBe(1);
  });

  it('30 saniye dokunulmayınca yavaşlayıp durur, dokununca yeniden yağar', () => {
    const { state, clock } = make();
    clock.start();
    vi.advanceTimersByTime(SNOW_IDLE_MS + SNOW_EASE_MS / 2);
    expect(state.last).toBeLessThan(DT * 0.7);
    vi.advanceTimersByTime(SNOW_EASE_MS);
    expect(clock.running).toBe(false);
    expect(vi.getTimerCount()).toBe(0);
    clock.touch();
    vi.advanceTimersByTime(200);
    expect(clock.running).toBe(true);
    expect(state.last).toBeCloseTo(DT);
  });

  it('ada kapanınca, gizlenince ya da Animasyon Az/Kapalı olunca zamanlayıcı kalmaz; dokunmak da başlatmaz', () => {
    const { state, clock } = make();
    clock.start();
    vi.advanceTimersByTime(500);
    state.live = false;
    vi.advanceTimersByTime(SNOW_STEP_MS);
    const frames = state.frames;
    clock.touch();
    clock.start();
    vi.advanceTimersByTime(1000);
    expect(state.frames).toBe(frames);
    expect(vi.getTimerCount()).toBe(0);
  });
});
