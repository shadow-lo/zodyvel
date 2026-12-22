import { describe, expect, it } from 'vitest';
import { agoLabel, cardView, dotLimits, leftLabel, limitTone, resetLabel, sourceName, STALE_MS } from '../src/lib/limits';
import type { PlanAccount } from '../src/lib/types';

const HOUR = 3_600_000;
const now = new Date(2026, 9, 20, 12, 0).getTime();

const acc = (over: Partial<PlanAccount> = {}): PlanAccount => ({
  slot: 1,
  label: '',
  dir: '',
  entry: 'cli',
  fiveHour: { pct: 73.4, resetsAt: now + 2 * HOUR + 10 * 60_000 },
  sevenDay: { pct: 41, resetsAt: now + 80 * HOUR },
  at: now,
  ...over,
});

describe('limit kartları (Z7)', () => {
  it('kalan yüzde, ton ve yenilenme', () => {
    const c = cardView(acc(), now);
    expect(c.title).toBe('1. hesap');
    expect(c.state).toBe('live');
    expect(c.source).toBe('CLI');
    expect(c.five).toMatchObject({ left: 27, tone: 'ok', reset: '2 sa 10 dk sonra yenilenir' });
    expect(c.five?.title).toBe('5 saatlik: %73 kullanıldı · 14:10 yenilenir');
    expect(c.week?.left).toBe(59);
    expect(cardView(acc({ fiveHour: { pct: 95, resetsAt: now + HOUR } }), now).five?.tone).toBe('bad');
  });

  it('veri yoksa boş, eskiyse son bilinen; yenilenen pencere %100', () => {
    expect(cardView(acc({ slot: 2, label: 'Kişisel', fiveHour: null, sevenDay: null, at: 0 }), now)).toMatchObject({ title: 'Kişisel', state: 'empty' });
    const old = cardView(acc({ at: now - 2 * HOUR }), now);
    expect(old).toMatchObject({ state: 'stale', ago: '2 sa önce' });
    expect(cardView(acc({ at: now - STALE_MS + 1 }), now).state).toBe('live');
    const reset = cardView(acc({ fiveHour: { pct: 99, resetsAt: now - 1 } }), now);
    expect(reset.five).toMatchObject({ left: 100, reset: 'yenilendi' });
  });

  it('Dots için hesap başına kalan (darı olan), veri yoksa null', () => {
    expect(dotLimits([acc(), acc({ slot: 2, fiveHour: null, sevenDay: null, at: 0 })], now)).toEqual([expect.closeTo(26.6, 5), null]);
    expect(dotLimits([acc({ sevenDay: { pct: 100, resetsAt: now + HOUR } })], now)).toEqual([0]);
    expect(dotLimits([acc({ fiveHour: { pct: 100, resetsAt: now - 1 }, sevenDay: null })], now)).toEqual([100]);
  });

  it('etiketler', () => {
    expect(resetLabel(now + 2 * HOUR, now)).toBe('14:00');
    expect(resetLabel(now + 80 * HOUR, now)).toBe('Cum 20:00');
    expect(limitTone(80)).toBe('warn');
    expect(leftLabel(45 * 60_000)).toBe('45 dk');
    expect(leftLabel(3 * HOUR)).toBe('3 sa');
    // Yuvarlama saate taşar: "1 sa 60 dk" ya da "60 dk" yazmaz.
    expect(leftLabel(2 * HOUR - 20_000)).toBe('2 sa');
    expect(leftLabel(HOUR - 20_000)).toBe('1 sa');
    expect(leftLabel(2 * HOUR + 10 * 60_000)).toBe('2 sa 10 dk');
    expect(leftLabel(80 * HOUR)).toBe('3 gün');
    expect(agoLabel(30_000)).toBe('az önce');
    expect(agoLabel(25 * HOUR)).toBe('1 gün önce');
    expect(sourceName('claude-desktop')).toBe('Masaüstü');
    expect(sourceName('')).toBe('');
  });
});
