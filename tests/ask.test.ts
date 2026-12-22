import { describe, expect, it } from 'vitest';
import { ASK_ITEMS, askSnap, type MessageLike } from '../src/lib/ask';

const msg = (id: number, from: 'me' | 'zody', extra: Partial<MessageLike> = {}): MessageLike => ({ id, from, text: `m${id}`, ...extra });

describe('askSnap', () => {
  it('yalnız bu açılışın mesajları, en çok ASK_ITEMS', () => {
    const list = [1, 2, 3, 4, 5, 6, 7].map(i => msg(i, i % 2 ? 'me' : 'zody'));
    const snap = askSnap(list, 2, false);
    expect(snap.items.map(i => i.id)).toEqual([4, 5, 6, 7]);
    expect(snap.items).toHaveLength(ASK_ITEMS);
    expect(askSnap(list, Number.MAX_SAFE_INTEGER, true)).toEqual({ busy: true, items: [] });
  });

  it('kart özeti ve çizilemeyen kart işareti', () => {
    const snap = askSnap(
      [msg(1, 'zody', { card: { id: 9, summary: 'Wi-Fi kapat', state: 'waiting' } }), msg(2, 'zody', { job: { plan: {} }, tone: 'info' })],
      1,
      false,
    );
    expect(snap.items[0]).toEqual({ id: 1, me: false, text: 'm1', more: false, card: { id: 9, summary: 'Wi-Fi kapat', state: 'waiting' } });
    expect(snap.items[1]).toMatchObject({ more: true, tone: 'info' });
  });

  it('rapor satırları metne eklenir', () => {
    const [it0] = askSnap([msg(3, 'zody', { lines: ['a', 'b'] })], 0, false).items;
    expect(it0?.text).toBe('m3\n· a\n· b');
  });
});
