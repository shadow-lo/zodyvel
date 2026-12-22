import { describe, expect, it } from 'vitest';
import { heldView, miniFor, noticeStays, peekable } from '../src/lib/live';
import { HELD_CAP, holdsResult, noticeFor, pushHeld, type AgentEvent } from '../src/lib/notice';
import { defaultSettings } from '../src/lib/types';

const ev = (session: string, files = 3, over: Partial<AgentEvent> = {}): AgentEvent => ({
  key: `${session}:done:${files}`,
  session,
  kind: 'done',
  tool: 'claude',
  project: 'Gezgin',
  turnMs: 252_000,
  files,
  ...over,
});

describe('sonuç bekler (F2)', () => {
  it('yalnız özellik açıkken ve dosya değiştiyse bekler', () => {
    expect(holdsResult(ev('a'), true)).toBe(true);
    expect(holdsResult(ev('a'), false)).toBe(false);
    expect(holdsResult(ev('a', 0), true)).toBe(false);
    expect(holdsResult(ev('a', 3, { kind: 'error' }), true)).toBe(false);
  });

  it('aynı oturumun eskisi düşer, sıra korunur, sınır var', () => {
    let list = pushHeld([], ev('a', 1));
    list = pushHeld(list, ev('b'));
    list = pushHeld(list, ev('a', 5));
    expect(list.map(h => [h.session, h.files])).toEqual([
      ['b', 3],
      ['a', 5],
    ]);
    let many = list;
    for (let i = 0; i < HELD_CAP + 5; i++) many = pushHeld(many, ev(`s${i}`));
    expect(many).toHaveLength(HELD_CAP);
  });

  it('bildirim: Bitiş gibi kalır, ilk sonuç gösterilir, en çok 3 sayılır', () => {
    const held = ['a', 'b', 'c', 'd'].map(s => pushHeld([], ev(s))[0]!);
    const n = noticeFor({ approvals: [], held })!;
    expect(n).toMatchObject({ mood: 'done', title: 'Bitti · 4 dk 12 sn · bekliyor', detail: 'Claude · Gezgin · 3 dosya değişti', more: 2 });
    expect(n.finish?.kind).toBe('result');
    expect(noticeStays(n)).toBe(true);
  });

  it('kısa olay bekleyen sonucu iter ama silmez', () => {
    const held = pushHeld([], ev('a'));
    const flash = ev('b', 0, { key: 'flash' });
    expect(noticeFor({ approvals: [], held, flash })?.key).toBe('flash');
  });

  it('taze değilse küçük hap; fareyle gelince kart', () => {
    const n = noticeFor({ approvals: [], held: pushHeld([], ev('a')) })!;
    expect(heldView(n, true)).toBe(n);
    const small = heldView(n, false)!;
    expect(small).toMatchObject({ title: 'Gezgin · 3 dosya', detail: 'sonuç bekliyor', held: true });
    expect(small.finish).toBeUndefined();
    expect(noticeStays(small)).toBe(true);
    expect(peekable('notice', small)).toBe(true);
    expect(miniFor('notice', { ...defaultSettings.notch, hover: 'mini' }, small)).toBeNull();
  });
});
