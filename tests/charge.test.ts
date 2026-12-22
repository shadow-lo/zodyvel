import { describe, expect, it } from 'vitest';
import { CHARGE_HOLD_MS, chargeLabel, chargeMoment, clockText } from '../src/lib/charge';
import type { Battery } from '../src/lib/types';

const bat = (over: Partial<Battery> = {}): Battery => ({ percent: 50, plugged: false, charging: false, saver: false, minutesLeft: null, ...over });
const at = (h: number, m: number) => new Date(2026, 11, 18, h, m).getTime();

describe('şarj anı', () => {
  it('ilk okuma ve pilsiz bilgisayar an üretmez', () => {
    expect(chargeMoment(null, bat(), at(9, 5), false)).toBeNull();
    expect(chargeMoment(bat(), null, at(9, 5), false)).toBeNull();
    expect(chargeMoment(null, null, at(9, 5), false)).toBeNull();
  });

  it('kablo takılınca yüzde ve saatle yeşil an', () => {
    const v = chargeMoment(bat({ percent: 64 }), bat({ percent: 64, plugged: true, charging: true }), at(9, 5), false);
    expect(v).toMatchObject({ kind: 'plug', percent: 64, clock: '09:05' });
    expect(chargeLabel(v!)).toContain('Şarj oluyor');
  });

  it('kablo çıkınca sessiz hâli', () => {
    expect(chargeMoment(bat({ plugged: true }), bat(), at(23, 59), false)).toMatchObject({ kind: 'unplug', clock: '23:59' });
  });

  it('şarjda %100e varınca bir kez Doldu', () => {
    const before = bat({ plugged: true, percent: 99 });
    const after = bat({ plugged: true, percent: 100 });
    expect(chargeMoment(before, after, at(12, 0), false)).toMatchObject({ kind: 'full' });
    expect(chargeMoment(before, after, at(12, 0), true)).toBeNull();
    // Zaten doluyken takılırsa takma anı çıkar, ayrıca Doldu çıkmaz.
    expect(chargeMoment(bat({ percent: 100 }), bat({ percent: 100, plugged: true }), at(12, 0), false)).toMatchObject({ kind: 'plug' });
    expect(chargeMoment(after, after, at(12, 0), false)).toBeNull();
  });

  it('pildeyken yüzde değişimi an üretmez', () => {
    expect(chargeMoment(bat({ percent: 50 }), bat({ percent: 49 }), at(10, 0), false)).toBeNull();
    expect(chargeMoment(bat({ plugged: true, percent: 70 }), bat({ plugged: true, percent: 71 }), at(10, 0), false)).toBeNull();
  });

  it('anahtar her olayda yenidir, süreler kısa', () => {
    const a = chargeMoment(bat(), bat({ plugged: true }), 1, false)!;
    const b = chargeMoment(bat(), bat({ plugged: true }), 2, false)!;
    expect(a.key).not.toBe(b.key);
    expect(CHARGE_HOLD_MS.plug).toBeLessThanOrEqual(2500);
    expect(clockText(at(7, 3))).toBe('07:03');
  });
});
