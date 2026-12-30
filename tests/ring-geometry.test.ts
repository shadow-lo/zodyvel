import { describe, expect, it } from 'vitest';
import { angle, hit, ICON_R, outside, subAngles, turn, wedge } from '../src/ring/geometry';

const pt = (r: number, a: number) => [Math.cos(a) * r, Math.sin(a) * r] as const;

describe('hit', () => {
  it('her dilimin simgesi kendi dilimini seçer', () => {
    for (let n = 4; n <= 10; n++)
      for (let i = 0; i < n; i++) expect(hit(...pt(ICON_R.in, angle(i, n)), n, null)).toEqual({ item: i, sub: -1 });
  });
  it('orta boş, yön sonsuza uzanır', () => {
    expect(hit(0, 10, 8, null)).toEqual({ item: -1, sub: -1 });
    expect(hit(0, -5000, 8, null)).toEqual({ item: 0, sub: -1 });
  });
  it('ikinci halkanın her öğesi seçilir, kategorinin uzağındaki yön seçilmez', () => {
    for (const parent of [0, 3, 6])
      for (let k = 1; k <= 8; k++)
        subAngles(angle(parent, 8), k).forEach((a, j) =>
          expect(hit(...pt(ICON_R.out, a), 8, { item: parent, count: k })).toEqual({ item: parent, sub: j }),
        );
    expect(hit(0, 250, 8, { item: 0, count: 3 })).toEqual({ item: 0, sub: -1 });
  });
  it('ikinci halka açıkken içeride başka dilim seçilir, ortada kategori kalır', () => {
    expect(hit(...pt(ICON_R.in, angle(4, 8)), 8, { item: 0, count: 3 })).toEqual({ item: 4, sub: -1 });
    expect(hit(0, 0, 8, { item: 2, count: 3 })).toEqual({ item: 2, sub: -1 });
  });
});

it('dışarısı ikinci halka açıkken genişler', () => {
  expect(outside(250, 0, false)).toBe(true);
  expect(outside(250, 0, true)).toBe(false);
});

it('gösterge kısa yoldan döner', () => {
  expect(turn(170, -170)).toBe(190);
  expect(turn(-90, -135)).toBe(-135);
  expect(turn(725, 0)).toBe(720);
});

it('dilim yolu kapalı ve sayıları geçerli', () => {
  const d = wedge(78, 190, 0, Math.PI / 4);
  expect(d).toMatch(/^M.*z$/);
  expect(d).not.toContain('NaN');
});
