import { describe, expect, it } from 'vitest';
import { MAX_PINS, dropIndex, moveTo, pinLetter } from '../src/lib/pins';

describe('sabitler', () => {
  it('sınır 12', () => expect(MAX_PINS).toBe(12));

  it('taşıma Rust move_to ile aynı', () => {
    const list = ['a', 'b', 'c', 'd'];
    expect(moveTo(list, 0, 2)).toEqual(['b', 'c', 'a', 'd']);
    expect(moveTo(list, 3, 0)).toEqual(['d', 'a', 'b', 'c']);
    expect(moveTo(list, 1, 99)).toEqual(['a', 'c', 'd', 'b']);
    expect(moveTo(list, 9, 0)).toEqual(list);
    expect(list).toEqual(['a', 'b', 'c', 'd']);
  });

  it('bırakma sırası orta noktalara göre', () => {
    const centers = [20, 64, 108, 152];
    expect(dropIndex(centers, 0, 10)).toBe(0);
    expect(dropIndex(centers, 0, 120)).toBe(2);
    expect(dropIndex(centers, 3, 30)).toBe(1);
    expect(dropIndex(centers, 1, 500)).toBe(3);
  });

  it('harf', () => {
    expect(pinLetter(' izmir')).toBe('İ');
    expect(pinLetter('')).toBe('?');
  });
});
