import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { angle, ICON_R, subAngles } from '../src/ring/geometry';
import { RingState } from '../src/ring/state.svelte';
import type { RingItem } from '../src/ring/types';

const item = (id: string, items?: RingItem[]): RingItem => ({ id, name: id, note: '', icon: 'file', color: '#ffffff', items });
const LIST = [item('a'), item('b', [item('b1'), item('b2'), item('b3')]), item('c'), item('d')];

const pick = vi.fn<(id: string) => Promise<string | null>>();
const close = vi.fn();
let ring: RingState;

const go = (a: number, r: number) => ring.move(Math.cos(a) * r, Math.sin(a) * r);
const toItem = (i: number) => go(angle(i, 4), ICON_R.in);
const toSub = (j: number) => go(subAngles(angle(1, 4), 3)[j]!, ICON_R.out);

beforeEach(() => {
  vi.useFakeTimers();
  pick.mockReset().mockResolvedValue(null);
  close.mockReset();
  ring = new RingState({ pick, close });
  ring.items = LIST;
  ring.show(0, 0);
});
afterEach(() => vi.useRealTimers());

it('imleç oynamadan hiçbir şey seçilmez, bırakınca menü açık kalır', () => {
  ring.show(-200, 0);
  ring.move(-205, 5);
  expect(ring.sel).toBe(-1);
  ring.release();
  expect(pick).not.toHaveBeenCalled();
  expect(ring.open).toBe(true);
});

it('basılı tut, öğeye git, bırak', () => {
  toItem(2);
  ring.release();
  expect(pick).toHaveBeenCalledExactlyOnceWith('c');
});

it('kategori ikinci halkayı açar, bırakınca kendisi seçilmez, alt öğesi seçilir', () => {
  toItem(1);
  expect(ring.sub).toBe(1);
  ring.release();
  expect(pick).not.toHaveBeenCalled();
  toSub(2);
  ring.release();
  expect(pick).toHaveBeenCalledExactlyOnceWith('b3');
});

it('ikinci halkaya çapraz giderken komşu dilimden kısa geçiş kategoriyi kapatmaz', () => {
  toItem(1);
  toItem(2);
  expect(ring.sub).toBe(1);
  toSub(1);
  vi.advanceTimersByTime(500);
  expect([ring.sub, ring.subSel]).toEqual([1, 1]);
  toItem(2);
  vi.advanceTimersByTime(100);
  expect(ring.sub).toBe(-1);
});

it('geçiş beklemesi sürerken bırakılırsa görünen seçim açılır', () => {
  toItem(1);
  toItem(2);
  ring.release();
  expect(pick).toHaveBeenCalledExactlyOnceWith('c');
});

it('tıklama: orta ve dışarı kapatır, dilim açar', () => {
  ring.click(0, 0);
  ring.click(260, 0);
  expect(close.mock.calls).toEqual([[true], [true]]);
  ring.click(0, 135);
  expect(pick).toHaveBeenCalledExactlyOnceWith('c');
});

it('klavye: oklarla gezilir, Enter kategoriye girer ve açar, Esc kapatır', () => {
  ring.key('ArrowRight');
  ring.key('ArrowRight');
  expect([ring.sel, ring.sub]).toEqual([1, 1]);
  ring.key('Enter');
  ring.key('ArrowLeft');
  expect(ring.subSel).toBe(2);
  ring.key('Enter');
  expect(pick).toHaveBeenCalledExactlyOnceWith('b3');
  ring.key('ArrowDown');
  expect([ring.sel, ring.subSel]).toEqual([1, -1]);
  ring.key('Escape');
  expect(close).toHaveBeenCalledWith(true);
  expect(ring.key('q')).toBe(false);
});

it('açılamayan öğenin nedeni görünür, yeni açılışa taşınmaz', async () => {
  pick.mockResolvedValue('Yerinde değil');
  toItem(0);
  ring.release();
  await vi.advanceTimersByTimeAsync(0);
  expect(ring.message).toBe('Yerinde değil');
  ring.release();
  ring.show(0, 0);
  await vi.advanceTimersByTimeAsync(0);
  expect(ring.message).toBeNull();
});

it('kapanırken seçim solma boyunca durur, sonra sıfırlanır; hemen yeniden açılış bozulmaz', () => {
  toItem(1);
  ring.hide();
  expect(ring.sub).toBe(1);
  ring.show(0, 0);
  expect(ring.sel).toBe(-1);
  toItem(2);
  vi.advanceTimersByTime(1000);
  expect([ring.open, ring.sel, ring.ready]).toEqual([true, 2, true]);
  ring.hide();
  vi.advanceTimersByTime(1000);
  expect(ring.sel).toBe(-1);
});

it('boş liste hataya düşmez, yalnız kapatılır', () => {
  ring.items = [];
  ring.move(0, 135);
  ring.key('ArrowRight');
  expect(ring.sel).toBe(-1);
  ring.key('Escape');
  expect(close).toHaveBeenCalledExactlyOnceWith(true);
});

it('boş kategori ikinci halkayı açmaz; içerik seçiliyken gelirse açılır, seçim yerinde kalır', () => {
  ring.items = [item('a'), item('b', []), item('c'), item('d')];
  toItem(1);
  expect([ring.sel, ring.sub]).toEqual([1, -1]);
  ring.release();
  expect(pick).not.toHaveBeenCalled();
  ring.update(LIST);
  expect([ring.sel, ring.sub]).toEqual([1, 1]);
  toSub(2);
  ring.update(LIST.map((it) => ({ ...it })));
  expect([ring.sub, ring.subSel]).toEqual([1, 2]);
});
