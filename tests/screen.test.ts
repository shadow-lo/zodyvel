import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { NOTCH, radiusFor, WINDOW } from '../src/island/levels';
import GEOMETRY from '../src/lib/geometry.json';
import { DEMO_SCREENS, missingScreen, SIZE } from '../src/lib/screen';

// Ada geometrisinin tek kaynağı: pencere/şerit/yarıçap src/lib/geometry.json'da (iki taraf da okur), ekran
// ölçeği ve ada boyutu çarpanı Rust'ta. İki tarafın aynı sayıları kullandığı burada denetlenir.
const island = readFileSync(new URL('../src-tauri/src/island.rs', import.meta.url), 'utf8');
const build = readFileSync(new URL('../src-tauri/build.rs', import.meta.url), 'utf8');
const display = readFileSync(new URL('../src-tauri/src/display.rs', import.meta.url), 'utf8');

function rustConst(source: string, name: string): number {
  const m = source.match(new RegExp(`const ${name}: (?:f64|u32) = ([\\d.]+);`));
  if (!m) throw new Error(`${name} yok`);
  return Number(m[1]);
}

describe('ada ölçüleri Rust ile aynı', () => {
  it('pencere, şerit ve köşe yarıçapı tek dosyadan (geometry.json)', () => {
    // Rust sabitleri build.rs ile aynı dosyadan üretilir; island.rs elle sayı yazmaz.
    expect(island).toContain('include!(concat!(env!("OUT_DIR"), "/geometry.rs"));');
    expect(island).not.toMatch(/const (WINDOW|NOTCH)_[WH]: f64 = [\d.]+;/);
    expect(build).toContain('../src/lib/geometry.json');
    expect([WINDOW.w, WINDOW.h, NOTCH.w, NOTCH.h]).toEqual([GEOMETRY.windowW, GEOMETRY.windowH, GEOMETRY.notchW, GEOMETRY.notchH]);
    // Rust radius_for testindeki örneklerle aynı sonuç.
    expect([radiusFor(NOTCH), radiusFor({ w: 184, h: 32 }), radiusFor({ w: 620, h: 190 })]).toEqual([3, 16, 22]);
  });

  it('ada boyutu aralığı', () => {
    expect(rustConst(display, 'SIZE_MIN')).toBe(SIZE.min);
    expect(rustConst(display, 'SIZE_MAX')).toBe(SIZE.max);
    expect(rustConst(display, 'SIZE_STEP')).toBe(SIZE.step);
    expect((SIZE.max - SIZE.min) % SIZE.step).toBe(0);
  });

  it('ekran kipleri', () => {
    expect(display).toContain('NAMES: [&\'static str; 3] = ["primary", "fixed", "cursor"]');
  });
});

describe('seçilen ekran', () => {
  it('bağlı değilse uyarılır', () => {
    expect(missingScreen(DEMO_SCREENS, '\\\\.\\DISPLAY2')).toBe(false);
    expect(missingScreen(DEMO_SCREENS, '\\\\.\\DISPLAY9')).toBe(true);
    // Henüz seçilmedi ya da liste okunamadı: uyarı yok.
    expect(missingScreen(DEMO_SCREENS, '')).toBe(false);
    expect(missingScreen([], '\\\\.\\DISPLAY9')).toBe(false);
  });
});
