import { afterEach, describe, expect, it } from 'vitest';
import { isoDay } from '../src/lib/agenda';
import { buildTree, TREE_CANVAS, TREE_ROWS, TREE_SIZE, treeDue } from '../src/lib/tree';
import { WINDOW } from '../src/island/levels';

/** Node ortamı; projede Node tipleri yok. */
const { env } = (globalThis as unknown as { process: { env: Record<string, string | undefined> } }).process;

const due = (today: string, treeDay = '', on = true) => treeDue({ on, treeDay, today });

describe('Noel ağacının günü', () => {
  it('yalnız 25 ve 26 Aralık', () => {
    expect(due('2026-12-24')).toBe(false);
    expect(due('2026-12-25')).toBe(true);
    expect(due('2026-12-26')).toBe(true);
    expect(due('2026-12-27')).toBe(false);
    expect(due('2026-11-25')).toBe(false);
  });

  it('aynı gün ikinci kez çıkmaz, ertesi yıl yine çıkar', () => {
    expect(due('2026-12-25', '2026-12-25')).toBe(false);
    expect(due('2027-12-25', '2026-12-25')).toBe(true);
  });

  it('25’inde çıktıysa 26’sında bir kez daha çıkar', () => {
    expect(due('2026-12-26', '2026-12-25')).toBe(true);
    expect(due('2026-12-26', '2026-12-26')).toBe(false);
  });

  it('anahtar kapalıyken çıkmaz', () => {
    expect(due('2026-12-25', '', false)).toBe(false);
  });
});

describe('saat dilimi', () => {
  const tz = env.TZ;
  afterEach(() => {
    if (tz === undefined) delete env.TZ;
    else env.TZ = tz;
  });

  it('gün bilgisayarın yerel saatiyle sayılır, UTC ile değil', () => {
    // Aynı an: İstanbul'da 25 Aralık 00:30, New York'ta 24 Aralık 16:30.
    const at = Date.UTC(2026, 11, 24, 21, 30);
    env.TZ = 'Europe/Istanbul';
    expect(due(isoDay(new Date(at)))).toBe(true);
    env.TZ = 'America/New_York';
    expect(due(isoDay(new Date(at)))).toBe(false);
    // New York'ta 26 Aralık 23:30, UTC'de ayın 27'si.
    expect(due(isoDay(new Date(Date.UTC(2026, 11, 27, 4, 30))))).toBe(true);
  });
});

describe('ağacın rakamları', () => {
  it('her seferinde aynı ağaç, tuvalin içinde', () => {
    const { points } = buildTree();
    expect(buildTree().points).toEqual(points);
    expect(Math.max(...points.map(p => p.r)) * 2).toBeLessThan(TREE_CANVAS.w);
    expect(points.every(p => p.row >= 0 && p.row < TREE_ROWS)).toBe(true);
    expect(points.filter(p => typeof p.light === 'number')).toHaveLength(40);
  });

  it('ada penceresine sığar', () => {
    expect(TREE_SIZE.w).toBeLessThan(WINDOW.w);
    expect(TREE_SIZE.h).toBeLessThan(WINDOW.h);
  });
});
