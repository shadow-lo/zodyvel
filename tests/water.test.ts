import { describe, expect, it } from 'vitest';
import { AFTER_NUDGE_MS, dayKey, drankLine, WATER_LATER_MS, waterBehind, waterDetail, waterDue, waterHint, waterPace, waterScale, waterToast, waterWord, weekDays, weekNames } from '../src/lib/water';

const at = (h: number, m = 0) => new Date(2026, 11, 22, h, m);
const MIN = 60_000;

describe('saatli bardak', () => {
  it('gün anahtarı yerel tarih, Rust biçiminde', () => {
    expect(dayKey(new Date(2026, 0, 5, 23, 59))).toBe('2026-01-05');
  });

  it('hedef su saatlerine eşit yayılır, dışında 0 ya da 1', () => {
    expect(waterPace(at(7), 9, 21)).toBe(0);
    expect(waterPace(at(15), 9, 21)).toBe(0.5);
    expect(waterPace(at(23), 9, 21)).toBe(1);
    expect(waterPace(at(12), 12, 12)).toBe(0);
  });

  it('yalnız tam bardak geride sayılır', () => {
    expect(waterBehind(at(15), 3, 8, 9, 21)).toBe(1);
    expect(waterBehind(at(14, 50), 3, 8, 9, 21)).toBe(0);
    expect(waterBehind(at(15), 5, 8, 9, 21)).toBe(0);
    expect(waterBehind(at(20, 59), 8, 8, 9, 21)).toBe(0);
  });

  it('aralık dolmadan, su saatleri dışında ve dürtmeden hemen sonra gelmez', () => {
    const now = at(15);
    const t = now.getTime();
    const base = { now, lastAt: null, nudgeAt: null, laterAt: null, everyMin: 60, from: 9, to: 21, since: 0 };
    expect(waterDue(base)).toBe(true);
    expect(waterDue({ ...base, since: t - 30 * MIN })).toBe(false);
    expect(waterDue({ ...base, lastAt: t - 50 * MIN })).toBe(false);
    expect(waterDue({ ...base, lastAt: t - 60 * MIN })).toBe(true);
    expect(waterDue({ ...base, lastAt: t - 40 * MIN, everyMin: 10 })).toBe(false);
    expect(waterDue({ ...base, now: at(8, 59) })).toBe(false);
    expect(waterDue({ ...base, now: at(21) })).toBe(false);
    expect(waterDue({ ...base, now: at(23, 30), to: 24 })).toBe(true);
    expect(waterDue({ ...base, nudgeAt: t - 5 * MIN })).toBe(false);
    expect(waterDue({ ...base, nudgeAt: t - AFTER_NUDGE_MS })).toBe(true);
  });

  it('"15 dk sonra" aralığı beklemeden yeniden sorar, eskisi unutulur', () => {
    const now = at(15);
    const t = now.getTime();
    const base = { now, lastAt: t - WATER_LATER_MS, nudgeAt: null, everyMin: 60, from: 9, to: 21, since: 0 };
    expect(waterDue({ ...base, laterAt: t + MIN })).toBe(false);
    expect(waterDue({ ...base, laterAt: t })).toBe(true);
    expect(waterDue({ ...base, laterAt: t - 3 * 60 * MIN })).toBe(false);
  });

  it('kart ne kadar geride olduğunu yazar', () => {
    const t = waterToast(at(15), 3, 8, 9, 21);
    expect(t.finish).toEqual({ kind: 'water', glasses: 3, goal: 8, drank: false, pace: 0.5 });
    expect(t.title).toBe('1 bardak geridesin');
    expect(t.detail).toBe('15:00 için 4 bardak iyi olurdu');
    expect(waterWord(at(15), 5, 8, 9, 21)).toBe('Tam zamanındasın');
    expect(waterWord(at(22), 6, 8, 9, 21)).toBe('2 bardak eksik');
    expect(waterWord(at(15), 8, 8, 9, 21)).toBe('Bugünlük tamam');
    expect(waterHint(at(15), 5, 8, 9, 21)).toBe('3 bardak kaldı');
    expect(waterDetail(8, 8)).toContain('hedef tamam');
    expect(drankLine(8, 8)).toBe('Günlük hedef tamam! 🎉');
  });

  it('ölçek su saatlerinin içinde, en çok altı saat', () => {
    expect(waterScale(9, 21).map(s => s.hour)).toEqual([10, 12, 14, 16, 18, 20]);
    expect(waterScale(9, 21)[1]!.at).toBe(0.25);
    for (let from = 5; from <= 14; from++)
      for (let to = 18; to <= 24; to++) {
        const s = waterScale(from, to);
        expect(s.length).toBeGreaterThan(1);
        expect(s.length).toBeLessThanOrEqual(6);
        expect(s.every(x => x.at > 0 && x.at < 1)).toBe(true);
      }
  });

  it('hafta bugünle biter, ay sınırını geçer', () => {
    expect(weekNames(at(1))).toEqual(['Çar', 'Per', 'Cum', 'Cmt', 'Paz', 'Pzt', 'Sal']);
    expect(weekDays(new Date(2027, 0, 3, 0, 5))).toEqual(['2026-12-28', '2026-12-29', '2026-12-30', '2026-12-31', '2027-01-01', '2027-01-02', '2027-01-03']);
  });
});
