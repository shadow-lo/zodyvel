import { describe, expect, it } from 'vitest';
import { cardHeight, LINGER_MS, MAX_ROWS, privacyState, step, sweep, sweepAt, usedFor, type PrivacyUse } from '../src/lib/privacy';
import { notchShown, notchView } from '../src/lib/live';
import { defaultSettings } from '../src/lib/types';

const mic = (app: string, since: number | null = 0): PrivacyUse => ({ app, kind: 'mic', since });
const cam = (app: string, since: number | null = 0): PrivacyUse => ({ app, kind: 'camera', since });

describe('renk', () => {
  it('yok, mikrofon, kamera, ikisi (aynı ya da ayrı uygulama)', () => {
    expect(privacyState([])).toBeNull();
    expect(privacyState([mic('Zoom')])).toBe('mic');
    expect(privacyState([cam('Zoom')])).toBe('cam');
    expect(privacyState([mic('Zoom'), cam('Zoom')])).toBe('both');
    expect(privacyState([mic('Discord'), cam('Kamera')])).toBe('both');
  });
});

describe('sönme gecikmesi', () => {
  it('hemen yanar, bitince LINGER_MS sonra söner', () => {
    const on = step([], [mic('Zoom')], 1000);
    expect(privacyState(on)).toBe('mic');
    expect(sweepAt(on)).toBeNull();
    const off = step(on, [], 5000);
    expect(privacyState(off)).toBe('mic');
    expect(sweepAt(off)).toBe(5000 + LINGER_MS);
    expect(sweep(off, 5000 + LINGER_MS - 1)).toHaveLength(1);
    expect(sweep(off, 5000 + LINGER_MS)).toEqual([]);
  });

  it('sönmeden geri gelen kaldığı yerden sürer; ikinci bildirim gecikmeyi uzatmaz', () => {
    const off = step(step([], [mic('Zoom', 1000)], 1000), [], 5000);
    expect(step(off, [], 5400)[0]).toMatchObject({ gone: 5000 });
    expect(step(off, [mic('Zoom', 5500)], 5500)).toEqual([{ app: 'Zoom', kind: 'mic', since: 1000, gone: null }]);
    expect(step(off, [mic('Zoom', 9000)], 9000)).toEqual([{ app: 'Zoom', kind: 'mic', since: 9000, gone: null }]);
  });

  it('kamera kapanınca mavi, gecikmeden sonra turuncuya döner', () => {
    const both = step([], [mic('Zoom'), cam('Zoom')], 0);
    const after = step(both, [mic('Zoom')], 3000);
    expect(privacyState(after)).toBe('both');
    expect(privacyState(sweep(after, 3000 + LINGER_MS))).toBe('mic');
  });
});

describe('kart', () => {
  it('aynı uygulamanın süreçleri tek satır; bilinmeyen başlangıç bilinmez kalır', () => {
    expect(step([], [mic('Chrome', 500), mic('Chrome', 200), cam('Chrome', 300)], 900)).toMatchObject([
      { app: 'Chrome', kind: 'mic', since: 200 },
      { app: 'Chrome', kind: 'camera', since: 300 },
    ]);
    expect(step([], [mic('Chrome', 500), mic('Chrome', null)], 900)[0]?.since).toBeNull();
  });

  it('süre: bilinmiyorsa boş, ilk dakikada "şimdi"', () => {
    expect(usedFor(null, 9e9)).toBe('');
    expect(usedFor(0, 59_000)).toBe('şimdi');
    expect(usedFor(0, 12 * 60_000)).toBe('12 dk');
  });

  it('boyu en çok MAX_ROWS satır ve "+n" satırı kadar', () => {
    expect(cardHeight(2)).toBeGreaterThan(cardHeight(1));
    expect(cardHeight(MAX_ROWS + 1)).toBe(cardHeight(20));
  });
});

it('gizli boştaki ada nokta yanınca görünür', () => {
  const input = { notice: null, prefs: { ...defaultSettings.notch, live: false }, agents: [], meters: [], mode: null, music: null, now: 0 };
  expect(notchShown(notchView(input))).toBe(false);
  expect(notchShown(notchView({ ...input, privacy: true }))).toBe(true);
});
