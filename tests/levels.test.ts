import { describe, expect, it } from 'vitest';
import { barFor, HIDDEN, FLAT_GAP, FLAT_H, hasSubRow, insetFor, COMPACT, LARGEST, MINI, morphArea, NOTCH, OVERSHOOT, radiusFor, sizeFor, WINDOW } from '../src/island/levels';
import { COMPACT_TABS, TABS } from '../src/lib/tabs';

describe('ada geometrisi', () => {
  it('kırpma payı adayı pencerenin üst ortasına koyar', () => {
    expect(insetFor(NOTCH)).toEqual({ t: 0, r: 310, b: 454, l: 310 });
    expect(insetFor(WINDOW)).toEqual({ t: 0, r: 0, b: 0, l: 0 });
  });

  it("Dock'ta ada pencerenin sol altına yaslanır; kapalıyken hiç alan kaplamaz", () => {
    expect(insetFor(MINI, true)).toEqual({ t: WINDOW.h - MINI.h, r: WINDOW.w - MINI.w, b: 0, l: 0 });
    expect(insetFor(HIDDEN, true)).toEqual({ t: WINDOW.h, r: WINDOW.w, b: 0, l: 0 });
    expect(insetFor(WINDOW, true)).toEqual(insetFor(WINDOW));
    expect(sizeFor(0, 'ai', HIDDEN)).toEqual(HIDDEN);
  });

  it('büyürken bölge yayın taşma payını da kapsar, pencereyi aşmaz', () => {
    expect(morphArea(NOTCH, MINI)).toEqual({ w: MINI.w + OVERSHOOT.w, h: MINI.h + OVERSHOOT.h });
    const detail = sizeFor(2, 'ai');
    const area = morphArea(MINI, detail);
    expect(area.w).toBeLessThanOrEqual(WINDOW.w);
    expect(area.h).toBeLessThanOrEqual(WINDOW.h);
  });

  it('küçülürken bölge eski alandır, taşma payı yok', () => {
    expect(morphArea(MINI, NOTCH)).toEqual(MINI);
  });

  it('K11: yalnız AI minili; sabit sekmeler her seviyede kendi boyunda', () => {
    expect(sizeFor(1, 'ai')).toEqual(MINI);
    // Ü1: ayrıntıda alt sayfa satırı (28 px) pencere boyuna eklenir.
    expect(sizeFor(2, 'pc')).toEqual({ w: 720, h: 244 + 28 });
    expect(sizeFor(1, 'pc')).toEqual(sizeFor(2, 'pc'));
  });

  it('kayıttaki her boy pencereye sığar (taşma payını morphArea pencereyle sınırlar)', () => {
    for (const t of TABS) {
      expect(t.size.w, t.id).toBeLessThanOrEqual(WINDOW.w);
      expect(t.size.h, t.id).toBeLessThanOrEqual(WINDOW.h);
    }
    expect(LARGEST.h).toBeLessThanOrEqual(WINDOW.h);
  });

  it('köşe yarıçapı boya göre (Rust apply_region ile aynı kural)', () => {
    expect(radiusFor(NOTCH)).toBe(3);
    expect(radiusFor({ w: 300, h: 36 })).toBe(18);
    expect(radiusFor(MINI)).toBe(22);
    expect(radiusFor(sizeFor(2, 'ai'))).toBe(22);
  });

  it('Ü1: alt sayfa satırı yalnız ayrıntıda ve çok sayfalı grupta; pencereyi aşmaz', () => {
    expect(hasSubRow(1, 'ai')).toBe(false);
    expect(barFor(1, 'ai')).toBe(36);
    expect(hasSubRow(2, 'ai')).toBe(true);
    expect(barFor(2, 'clock')).toBe(64);
    expect(hasSubRow(2, 'zody')).toBe(false);
    expect(sizeFor(2, 'zody').h).toBe(360);
    // Kokpit (K1): AI tek sayfalı Kokpit grubunda, alt satır yok; K4'ten beri Bağlam da tek sayfa.
    expect(hasSubRow(2, 'ai', 'cockpit')).toBe(false);
    expect(sizeFor(2, 'ai', null, 'cockpit').h).toBe(440);
    expect(barFor(2, 'shelf', 'cockpit')).toBe(36);
    expect(barFor(2, 'context', 'cockpit')).toBe(36);
    expect(sizeFor(2, 'agenda').h).toBe(WINDOW.h);
    for (const t of TABS) expect(sizeFor(2, t.id).h, t.id).toBeLessThanOrEqual(WINDOW.h);
  });

  it('Sekmeler: ada yalnız iki boy kullanır, pencereyi aşmaz; diğer temaların boyu aynı kalır', () => {
    const sizes = new Set(TABS.map(t => sizeFor(2, t.id, null, 'tabs').h));
    expect([...sizes].sort()).toEqual([FLAT_H.short, FLAT_H.tall]);
    expect(FLAT_H.tall).toBeLessThanOrEqual(WINDOW.h);
    expect(sizeFor(2, 'ai', null, 'tabs')).toEqual({ w: 720, h: FLAT_H.tall });
    expect(sizeFor(2, 'music', null, 'tabs')).toEqual({ w: 720, h: FLAT_H.short });
    expect(sizeFor(2, 'zody').h).toBe(360);
    expect(barFor(2, 'zody', 'tabs')).toBe(36 + FLAT_GAP);
    expect(sizeFor(1, 'ai', null, 'tabs')).toEqual({ w: MINI.w, h: MINI.h + FLAT_GAP });
  });

  it('seviye 0: çentik boyu verilirse o, yoksa ince şerit', () => {
    expect(sizeFor(0, 'ai')).toEqual(NOTCH);
    expect(sizeFor(0, 'ai', { w: 320, h: 36 })).toEqual({ w: 320, h: 36 });
  });
  it('Z3: AI minisi kısa satırlar kadar uzar, pencereyi aşmaz; başka sekmede ek boy yok', () => {
    expect(sizeFor(1, 'ai', null, 'zody', 60)).toEqual({ w: MINI.w, h: MINI.h + 60 });
    expect(sizeFor(1, 'ai', null, 'zody', 9999).h).toBe(WINDOW.h);
    expect(sizeFor(1, 'pc', null, 'zody', 60)).toEqual(sizeFor(1, 'pc'));
    expect(sizeFor(2, 'ai', null, 'zody', 60)).toEqual(sizeFor(2, 'ai'));
  });
});

describe('Sade', () => {
  it('sekme değişince boy sabit, pencereyi aşmaz; büyüyen AI ekranı Sekmeler\'deki boyda', () => {
    for (const t of [...TABS, ...COMPACT_TABS]) expect(sizeFor(1, t.id, null, 'sade', 60, { w: 700, h: 400 }), t.id).toEqual({ w: 420, h: 196 });
    expect(COMPACT.w).toBeLessThanOrEqual(WINDOW.w);
    expect(COMPACT.h).toBeLessThanOrEqual(WINDOW.h);
    expect(sizeFor(2, 'ai', null, 'sade')).toEqual(sizeFor(2, 'ai', null, 'tabs'));
    expect(barFor(1, 'music', 'sade')).toBe(barFor(2, 'music', 'tabs'));
  });
});
