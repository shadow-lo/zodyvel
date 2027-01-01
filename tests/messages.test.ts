// Mesaj kartları (lib/messages.ts): toplama, gizleme, sıra.
import { describe, expect, it } from 'vitest';
import { allowed, messageEntry } from '../src/lib/messages';
import { enqueue, lineUp, noticeOf, settleEntry, type Entry } from '../src/lib/notice-queue';
import type { ApprovalRequest, MsgApp } from '../src/lib/types';

const note = (id: number, title: string, body = `metin ${id}`) => ({ id, app: 'Discord', aumid: 'com.squirrel.Discord.Discord', title, body });
const add = (list: Entry[], id: number, title: string, app: MsgApp = 'discord', body?: string) => enqueue(list, messageEntry(list, note(id, title, body), app));
const PREFS = { on: true, discord: true, whatsapp: true, hideText: false };

describe('toplama', () => {
  it('aynı kişiden art arda gelenler tek kart, yazı en yenisinin', () => {
    const list = add(add(add([], 1, 'Ali'), 2, 'Ali'), 3, 'ali');
    expect(list).toHaveLength(1);
    expect(noticeOf(list[0]!).detail).toBe('metin 3 · +2 mesaj daha');
  });
  it('başka kişi ve başka uygulama ayrı kart; kapanan karttan sonra sayı baştan', () => {
    const list = add(add(add([], 1, 'Ali'), 2, 'Ece'), 3, 'Ali', 'whatsapp');
    expect(list).toHaveLength(3);
    expect(add(settleEntry(list, list[0]!.id), 4, 'Ali').at(-1)!.folded).toBe(0);
  });
});

it('kart son mesajın fotoğrafını taşır', () => {
  const entry = messageEntry([], { ...note(1, 'Ali'), photo: 'data:image/png;base64,AA' }, 'discord');
  expect(noticeOf(enqueue([], entry)[0]!).win?.photo).toBe('data:image/png;base64,AA');
  expect(noticeOf(add([], 2, 'Ece')[0]!).win?.photo).toBeNull();
});

it('metin gizliyken yalnız ad yazar; ayar değişince uymayan kart düşer', () => {
  const shown = noticeOf(add([], 1, 'Ali')[0]!);
  const hidden = noticeOf(add([], 1, 'Ali', 'discord', '')[0]!);
  expect([hidden.title, hidden.detail]).toEqual(['Ali', 'Yeni mesaj']);
  expect([allowed(shown, PREFS), allowed(shown, { ...PREFS, hideText: true }), allowed(hidden, { ...PREFS, hideText: true })]).toEqual([true, false, true]);
  expect([allowed(shown, { ...PREFS, discord: false }), allowed(shown, { ...PREFS, on: false }), allowed(shown, undefined)]).toEqual([false, false, false]);
});

it('onay bekleyen istek mesajın önünde durur', () => {
  const ask = { id: 'r', actionable: true } as ApprovalRequest;
  const line = lineUp({ entries: add([], 1, 'Ali'), approvals: [ask], seen: new Set(), late: () => false, now: 0 });
  expect([line.top?.kind, line.waiting]).toEqual(['approval', 1]);
});
