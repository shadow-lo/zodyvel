import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { SURFACES, THEMES } from '../src/lib/theme';

// Sade widget kartları her vurgu ve ada renginde okunur mu? Değerler dosyalardan okunur: colors.css'te bir renk
// değişince burası da onu dener.
const read = (path: string) => readFileSync(new URL(path, import.meta.url), 'utf8');
const base = read('../src/styles/base.css');
const [colors, rest] = read('../src/widgets/colors.css').split('── Siyah görünüm ──') as [string, string];
const black = rest.split('── Renkli görünüm ──')[0]!;

type Rgb = [number, number, number];
const hex = (h: string): Rgb => {
  const s = h.length === 4 ? [...h.slice(1)].map(c => c + c).join('') : h.slice(1);
  return [0, 2, 4].map(i => parseInt(s.slice(i, i + 2), 16) / 255) as Rgb;
};
const toLinear = (c: number) => (c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4);
const toGamma = (c: number) => Math.min(1, Math.max(0, c <= 0.0031308 ? c * 12.92 : 1.055 * c ** (1 / 2.4) - 0.055));
const mix = (a: Rgb, b: Rgb, t: number) => a.map((v, i) => v * t + b[i]! * (1 - t)) as Rgb;

function contrast(a: Rgb, b: Rgb): number {
  const lum = (c: Rgb) => 0.2126 * toLinear(c[0]) + 0.7152 * toLinear(c[1]) + 0.0722 * toLinear(c[2]);
  const [hi, lo] = [lum(a), lum(b)].sort((x, y) => y - x);
  return (hi! + 0.05) / (lo! + 0.05);
}

/** base.css --dock-tile: vurgunun tonu, verilen açıklık, en çok 0.014 renk. */
function tile(accent: string, light: number): Rgb {
  const [r, g, b] = hex(accent).map(toLinear) as Rgb;
  const [l, m, s] = [0.4122 * r + 0.5363 * g + 0.0515 * b, 0.2119 * r + 0.6807 * g + 0.1074 * b, 0.0883 * r + 0.2817 * g + 0.63 * b].map(Math.cbrt) as Rgb;
  const A = 1.978 * l - 2.4286 * m + 0.4506 * s;
  const B = 0.0259 * l + 0.7828 * m - 0.8087 * s;
  const c = Math.hypot(A, B);
  const k = c ? Math.min(c * 0.5, 0.014) / c : 0;
  const [L, M, S] = [light + 0.3963 * A * k + 0.2158 * B * k, light - 0.1056 * A * k - 0.0639 * B * k, light - 0.0895 * A * k - 1.2915 * B * k].map(v => v ** 3) as Rgb;
  return [4.0767 * L - 3.3077 * M + 0.2309 * S, -1.2684 * L + 2.6098 * M - 0.3413 * S, -0.0042 * L - 0.7034 * M + 1.7076 * S].map(toGamma) as Rgb;
}

const pick = (css: string, name: string) => css.match(new RegExp(`${name}:\\s*([^;]+);`))![1]!;
const wl = [...base.matchAll(/--wl:\s*([\d.]+);/g)].map(m => Number(m[1]));
/** Su kartının kendi mavisi ve yoğunluğu (temadan bağımsız). */
const waterRule = colors.match(/\.widget\.water \{([^}]+)\}/)![1]!;
const [waterBlue, waterInk, waterDepth] = [hex(pick(waterRule, '--w-main')), hex(pick(waterRule, '--w-on')), Number(pick(waterRule, '--w-water'))];
const alpha = (css: string, name: string) => Number(pick(css, name).match(/([\d.]+)\)$/)![1]);
const fill = alpha(colors, '--w-fill');
const [text, dim] = [hex(pick(base, '--text')), hex(pick(base, '--text-2'))];
const states = ['--green', '--amber', '--working', '--red'].map(n => [n, hex(pick(base, n))] as const);
const tones = [...colors.matchAll(/--w-tone:\s*(#[0-9a-f]{6});/g)].map(m => hex(m[1]!));

describe('sade widget renkleri', () => {
  it('karo zemini base.css kuralıyla aynı', () => {
    expect(pick(base, '--dock-tile')).toBe('oklch(from var(--accent) var(--wl) min(calc(c * 0.5), 0.014) h)');
    expect(pick(colors, '--w-bg')).toBe('var(--dock-tile)');
    expect(wl).toHaveLength(2);
  });

  for (const theme of THEMES)
    for (const surface of SURFACES)
      it(`${theme.name} + ${surface.name}: yazı ≥ 4,5; simge, nokta ve çubuk ≥ 3`, () => {
        const bg = tile(theme.accent, surface.id === 'siyah' ? wl[0]! : wl[1]!);
        const accent = hex(theme.accent);
        const button = mix([1, 1, 1], bg, fill);
        const water = mix(waterBlue, bg, waterDepth);
        for (const [name, ground] of [['zemin', bg], ['düğme', button], ['su', water]] as const) {
          expect(contrast(text, ground), `yazı / ${name}`).toBeGreaterThanOrEqual(4.5);
          expect(contrast(dim, ground), `ikincil / ${name}`).toBeGreaterThanOrEqual(4.5);
        }
        expect(contrast(hex(theme.onAccent), accent), 'ana düğme').toBeGreaterThanOrEqual(4.5);
        expect(contrast(accent, bg), 'vurgu').toBeGreaterThanOrEqual(3);
        for (const [name, c] of states) expect(contrast(c, bg), name).toBeGreaterThanOrEqual(3);
        for (const tone of [...tones, hex(theme.accent2), hex(theme.accentSoft)]) expect(contrast(tone, bg), 'simge').toBeGreaterThanOrEqual(3);
      });
});

it('su kartının düğmesi okunur', () => {
  expect(contrast(waterInk, waterBlue)).toBeGreaterThanOrEqual(4.5);
});

describe('siyah widget renkleri', () => {
  const bg = hex(pick(black, '--w-bg'));
  it('dock karosu aynı siyahı kullanır', () => {
    expect(pick(base, '--dock-card')).toBe(pick(black, '--w-bg'));
    expect(pick(base, '--dock-card-line')).toBe(pick(black, '--w-edge'));
  });
  it('zemin gerçekten siyah tonunda, kenarı siyah duvar kâğıdında seçilir', () => {
    expect(Math.max(...bg)).toBeLessThan(0.06);
    expect(contrast(mix([1, 1, 1], bg, alpha(black, '--w-edge')), [0, 0, 0])).toBeGreaterThan(1.2);
  });
  for (const theme of THEMES)
    it(`${theme.name}: yazı ≥ 4,5; vurgu ve nokta ≥ 3`, () => {
      const accent = hex(theme.accent);
      for (const ground of [bg, mix([1, 1, 1], bg, alpha(black, '--w-fill')), mix(waterBlue, bg, waterDepth)]) {
        expect(contrast(text, ground)).toBeGreaterThanOrEqual(4.5);
        expect(contrast(dim, ground)).toBeGreaterThanOrEqual(4.5);
      }
      expect(contrast(accent, bg)).toBeGreaterThanOrEqual(3);
      for (const [name, c] of states) expect(contrast(c, bg), name).toBeGreaterThanOrEqual(3);
    });
});

describe('hava kartının gökyüzü', () => {
  const sky = [...colors.matchAll(/\.widget\.weather\.scene(\.\w+)? \{([^}]+)\}/g)];
  it('gündüz, gece ve yağışlı', () => expect(sky.map(m => m[1] ?? '')).toEqual(['', '.night', '.wet']));
  for (const [, name, rule] of sky)
    it(`${name ?? 'gündüz'}: beyaz ve soluk yazı ≥ 4,5`, () => {
      for (const key of ['--w-sky', '--w-sky-end', '--w-ground']) {
        const ground = hex(pick(rule!, key));
        expect(contrast([1, 1, 1], ground), key).toBeGreaterThanOrEqual(4.5);
        expect(contrast(mix([1, 1, 1], ground, alpha(sky[0]![2]!, '--w-dim')), ground), `soluk / ${key}`).toBeGreaterThanOrEqual(4.5);
      }
    });
});
