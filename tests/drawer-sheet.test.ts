// Widget çekmecesinin gövdesi (sheet.ts): çentikten doğar, köşesi hep yuvarlaktır, çizdiği her yer bildirilir, yarıda
// dönen hareket sıçramaz.
import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { Body, CLOSE, MOVE, settle, type Shape } from '../src/widgets/rail/spring';
import { covered, openShape, region, SHEET, sheetPieces, shutShape, SLIM, SOLO } from '../src/widgets/sheet';

const attached = { offset: 0, center: 500, notch: 124, side: 'right' } as const;
const solo = { offset: 42, center: 500, notch: 200, side: 'right' } as const;
const [Y, H] = [120, 760];
const times = (s: readonly [number, number]) => Array.from({ length: 61 }, (_, i) => (i / 60) * settle(s));

describe('çekmecenin gövdesi', () => {
  it('kapalı biçim Rust çentiğiyle aynı', () => {
    const rust = readFileSync('src-tauri/src/widgets/notch.rs', 'utf8');
    const n = (re: RegExp) => Number(re.exec(rust)?.[1]);
    expect([n(/SLIM: Body = Body \{ w: ([\d.]+)/), n(/SLIM: Body = .*radius: ([\d.]+)/), n(/SLIM: Body = .*shoulder: ([\d.]+)/), n(/const SLIM_H: f64 = ([\d.]+)/)]).toEqual([SLIM.w, SLIM.r, SLIM.q, SLIM.h + 2 * SLIM.q]);
    expect(shutShape(attached, H)).toMatchObject({ w: 12, h: 110, y: 445, r: 6, q: 7 });
    expect(shutShape({ ...attached, notch: 60 }, H), 'raylı çentikte onun çıkıntısı').toMatchObject({ w: 14, h: 44, y: 478 });
  });

  for (const [name, view, size] of [['çekmece', attached, SHEET], ['Kısayollar paneli', solo, SOLO]] as const)
    it(`${name}: açılıp kapanırken biçim bozulmaz ve bildirilen yerde kalır`, () => {
      const shut = shutShape(view, H);
      const body = new Body(shut);
      const open = openShape(view, Y, H);
      const inside = (s: Shape, boxes: number[][]) => {
        const [x0, x1] = [1000 - view.offset - s.w, 1000 - view.offset];
        return boxes.some(([x, y, w, h]) => x0 >= x! - 0.5 && x1 <= x! + w! + 0.5 && s.y - s.q >= y! - 0.5 && s.y + s.h + s.q <= y! + h! + 0.5);
      };
      const ok = (s: Shape) => s.h >= 2 * s.r - 0.5 && s.w > 0 && (!view.offset || s.w >= 2 * s.r - 1);
      body.aim(open, MOVE, 60);
      for (const t of times(MOVE)) {
        const s = body.shape(t);
        expect(ok(s), `açılış ${t.toFixed(2)}: ${JSON.stringify(s)}`).toBe(true);
        expect(inside(s, region(body.goal, shut, view, 1000)), `açılış ${t.toFixed(2)}`).toBe(true);
      }
      expect(body.shape(settle(MOVE)).w).toBeCloseTo(size.w, 0);
      body.aim(shut, CLOSE, 60);
      for (const t of times(CLOSE)) {
        expect(ok(body.shape(t)), `kapanış ${t.toFixed(2)}`).toBe(true);
        expect(inside(body.shape(t), region(body.goal, { ...shut, ...open }, view, 1000)), `kapanış ${t.toFixed(2)}`).toBe(true);
      }
    });

  it('kapanırken geri dönülünce bulunduğu yerden sürer', () => {
    const body = new Body({ ...shutShape(attached, H), ...openShape(attached, Y, H) });
    body.aim(shutShape(attached, H), CLOSE, 60);
    const before = body.shape(0.12);
    body.aim(openShape(attached, Y, H), MOVE, 0.12);
    expect(body.shape(0).w).toBeCloseTo(before.w, 5);
    expect(Math.abs(body.shape(0.005).w - before.w)).toBeLessThan(12);
    expect(body.shape(settle(MOVE)).w).toBeCloseTo(400, 0);
  });

  it('kart, gövde yerini örtünce belirir: ortadaki önce', () => {
    const body = new Body(shutShape(attached, H));
    body.aim(openShape(attached, Y, H), MOVE, 60);
    const at = (y0: number, y1: number) => covered(t => body.shape(t), y0, y1, 400);
    const [mid, end] = [at(400, 576), at(Y + 580, Y + H - 16)];
    expect(mid).toBeGreaterThan(0);
    expect(mid).toBeLessThanOrEqual(end);
    expect(end).toBeLessThan(600);
  });

  it('içerik gövdeyle birlikte kenardan çıkar; ayrı duran panelde yerinde kalır', () => {
    const half = { ...shutShape(attached, H), w: 200 };
    expect(sheetPieces(half, attached).slide).toContain('translate(200.00px');
    expect(sheetPieces(half, { ...attached, side: 'left' }).slide).toContain('translate(-200.00px');
    expect(sheetPieces(half, solo).slide).toContain('translate(0.00px');
  });

  it('durunca yalnız panel ve omuzları bildirilir', () => {
    expect(region({ w: 400, y: Y, h: H }, null, attached, 1000)).toEqual([[600, Y, 400, H], [984, Y - 16, 16, H + 32]]);
    expect(region({ w: 330, y: Y, h: H }, null, { ...solo, side: 'left' }, 1000)).toEqual([[42, Y, 330, H]]);
  });
});
