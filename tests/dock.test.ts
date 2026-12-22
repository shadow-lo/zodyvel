import { describe, expect, it } from 'vitest';
import { clockText, msToNextMinute } from '../src/dock/clock';

describe('dock saati', () => {
  it('saat ve tarih iki haneli', () => {
    expect(clockText(new Date(2026, 11, 4, 9, 5, 30))).toEqual({ time: '09:05', date: '04.12.2026' });
    expect(clockText(new Date(2026, 0, 31, 23, 59))).toEqual({ time: '23:59', date: '31.01.2026' });
  });

  it('bir sonraki dakikaya kalan süre', () => {
    expect(msToNextMinute(new Date(2026, 0, 1, 10, 0, 0, 0))).toBe(60_000);
    expect(msToNextMinute(new Date(2026, 0, 1, 10, 0, 59, 900))).toBe(250);
    expect(msToNextMinute(new Date(2026, 0, 1, 10, 0, 30, 0))).toBe(30_000);
  });
});
