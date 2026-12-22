import { describe, expect, it } from 'vitest';
import { motionLevel, setMotion } from '../src/lib/motion';

describe('animasyon düzeyi (G12)', () => {
  it('eski reduceMotion Kapalı sayılır, alan yoksa Tam', () => {
    expect(motionLevel({ reduceMotion: true })).toBe('off');
    expect(motionLevel({ reduceMotion: false })).toBe('full');
    expect(motionLevel({ reduceMotion: false, motion: 'less' })).toBe('less');
  });
  it('Windows animasyonları kapalıyken Tam yerine Az; Kapalı değişmez', () => {
    expect(motionLevel({ reduceMotion: false, motion: 'full' }, true)).toBe('less');
    expect(motionLevel({ reduceMotion: true, motion: 'off' }, true)).toBe('off');
  });
  it('seçim iki alanı birlikte yazar', () => {
    const s: { reduceMotion: boolean; motion?: 'full' | 'less' | 'off' } = { reduceMotion: false };
    setMotion(s, 'off');
    expect(s).toEqual({ reduceMotion: true, motion: 'off' });
    setMotion(s, 'less');
    expect(s).toEqual({ reduceMotion: false, motion: 'less' });
  });
});
