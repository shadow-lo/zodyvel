import { describe, expect, it } from 'vitest';
import { copyName, drawing, freshName, MAX_NAME, merged, PRESETS, stripBox, stripCols, uniqueName, withPreset, type Look } from '../src/profiles/model';
import { defaultSettings } from '../src/lib/types';

const live: Look = { settings: structuredClone(defaultSettings), dock: { enabled: true, style: 'bar', size: 'compact', theme: 'same' } };

describe('profil adları', () => {
  it('yeni ad boşta olan ilk sıra numarasıdır', () => {
    expect(freshName([{ name: 'Profil 1' }])).toBe('Profil 2');
    expect(freshName([{ name: 'Profil 1' }, { name: 'Profil 3' }])).toBe('Profil 4');
  });
  it('kopya ve hazır profil adı tekrar etmez, sınırı aşmaz', () => {
    expect(copyName('Oyun', [])).toBe('Oyun kopyası');
    expect(copyName('Oyun', [{ name: 'Oyun kopyası' }])).toBe('Oyun kopyası 2');
    const long = copyName('Çok uzun bir profil adı', []);
    expect(long.endsWith(' kopyası')).toBe(true);
    expect(long.length).toBeLessThanOrEqual(MAX_NAME);
    expect(uniqueName('a'.repeat(24), [{ name: 'a'.repeat(24) }])).toBe(`${'a'.repeat(22)} 2`);
  });
});

describe('hazır profiller', () => {
  it('yalnız kendi alanlarını değiştirir, verilene dokunmaz', () => {
    const before = structuredClone(live);
    for (const p of PRESETS) {
      const next = withPreset(live, p.id);
      expect(next.settings?.start?.enabled).toBe(live.settings?.start?.enabled);
      expect(next.dock?.enabled).toBe(true);
    }
    expect(live).toEqual(before);
  });
  it('dizi ve sayı olduğu gibi geçer, boş taban sorun olmaz', () => {
    expect(merged({ a: { b: 1, c: [1, 2] } }, { a: { c: [3] } })).toEqual({ a: { b: 1, c: [3] } });
    expect(merged(null, { a: { b: 2 } })).toEqual({ a: { b: 2 } });
  });
});

describe('küçük ekran', () => {
  it('kapalı parçalar çizilmez, tanınmayan değer varsayılana iner', () => {
    expect(drawing({})).toMatchObject({ layout: 'tabs', widgets: 'none', dock: null, start: 'none', island: true });
    expect(drawing({ settings: { start: { enabled: true, look: '?' } }, dock: { enabled: true, style: '?' } })).toMatchObject({ start: 'island', dock: 'pill' });
  });
  it('widget yeri: masaüstü, çentik ya da hiçbiri', () => {
    const at = (f: object) => drawing({ settings: { features: { widgets: true, ...f } } }).widgets;
    expect([at({ widgetsDesktop: true }), at({ widgetsDesktop: false }), at({ widgetsDesktop: false, widgetsEdge: false })]).toEqual(['desktop', 'notch', 'none']);
  });
  it('Piksel rengini adadan, Dock kendi temasından alır', () => {
    const d = drawing(withPreset(live, 'seker'));
    expect(d).toMatchObject({ pixel: true, dockPixel: true, dock: 'islands', accent: d.dockAccent });
    expect(drawing(merged(withPreset(live, 'seker'), { dock: { theme: 'plain' } }) as Look).dockPixel).toBe(false);
  });
  it("Zody Dock'tayken üstte ada çizilmez", () => {
    expect(drawing({ dock: { enabled: true, zodyHere: true } }).island).toBe(false);
    expect(drawing({ dock: { enabled: false, zodyHere: true } }).island).toBe(true);
  });
});

describe('ada şeridi', () => {
  it('sekiz profille de ada penceresine sığar; dörtten sonra iki sıra', () => {
    for (let n = 1; n <= 8; n++) {
      const { w, h } = stripBox(n);
      expect(w, `${n}`).toBeLessThanOrEqual(740);
      expect(h, `${n}`).toBeLessThanOrEqual(460);
      expect(stripCols(n) * (n > 4 ? 2 : 1)).toBeGreaterThanOrEqual(n);
    }
    expect([1, 2, 4, 5, 8].map(stripCols)).toEqual([2, 2, 4, 3, 4]);
  });
});
