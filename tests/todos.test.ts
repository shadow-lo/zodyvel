import { describe, expect, it } from 'vitest';
import { ALL, cleanTag, matches, openCount, splitTag, tagsOf, visibleTodos } from '../src/lib/todos';
import type { Todo } from '../src/lib/types';

const t = (id: number, tag: string, done = false): Todo => ({ id, text: `iş ${id}`, done, tag });
const list = [t(1, 'Zodyvels'), t(2, '', true), t(3, 'zodyvels', true), t(4, 'Ev'), t(5, '')];

describe('yapılacaklar (Z6)', () => {
  it('etiketler tekil, alfabetik; öneriler eklenir', () => {
    expect(tagsOf(list)).toEqual(['Ev', 'Zodyvels']);
    expect(tagsOf(list, ['#Api', 'ev', ' '])).toEqual(['Api', 'Ev', 'Zodyvels']);
  });
  it('süzgeç: hepsi, etiket (harf duyarsız), etiketsiz; açıklar önce', () => {
    expect(visibleTodos(list, ALL).map(x => x.id)).toEqual([1, 4, 5, 2, 3]);
    expect(visibleTodos(list, 'Zodyvels').map(x => x.id)).toEqual([1, 3]);
    expect(visibleTodos(list, '').map(x => x.id)).toEqual([5, 2]);
    expect(matches(t(9, 'Ev'), 'ev')).toBe(true);
    expect(openCount(list, ALL)).toBe(3);
    expect(openCount(list, 'Zodyvels')).toBe(1);
  });
  it('#etiket yazıdan ayrılır; yoksa açık süzgeç', () => {
    expect(splitTag('Testleri yaz #Zodyvels')).toEqual({ text: 'Testleri yaz', tag: 'Zodyvels' });
    expect(splitTag('#api uç noktası #ikinci')).toEqual({ text: 'uç noktası', tag: 'api' });
    expect(splitTag('Market', 'Ev')).toEqual({ text: 'Market', tag: 'Ev' });
    expect(splitTag('C# öğren')).toEqual({ text: 'C# öğren', tag: '' });
    expect(cleanTag('##' + 'a'.repeat(50)).length).toBe(40);
  });
});
