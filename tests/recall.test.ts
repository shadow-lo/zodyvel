import { describe, expect, it } from 'vitest';
import { mergeRecall, RECALL_MAX, recallEntries } from '../src/lib/recall.svelte';
import type { DoneEntry } from '../src/lib/cockpit';
import type { Recall } from '../src/lib/types';

const entry = (over: Partial<DoneEntry>): DoneEntry => ({ key: 'k', at: 1000, kind: 'done', session: 'claude:1', name: 'zodyvels · Claude', text: 'Çalıştırıyor · pnpm test', files: '', took: null, ...over });
const rec = (session: string, at: number): Recall => ({ session, name: session, folder: '', text: '', status: 'done', at });

describe('dünden kalan (kalıcı kayıt girdileri)', () => {
  it('yalnız bitti/hata; metin ajanın son sözünden, adım ya da komut değil', () => {
    const agents = [{ id: 'claude:1', folder: 'C:\\work\\zodyvels', lastReply: '**Testler** geçti. Yarın README.' }];
    const out = recallEntries([entry({}), entry({ kind: 'approval', key: 'a' }), entry({ kind: 'error', key: 'e', session: 'claude:2', at: 2000 })], agents);
    expect(out).toEqual([
      { session: 'claude:1', name: 'zodyvels · Claude', folder: 'C:\\work\\zodyvels', text: 'Testler geçti. Yarın README.', status: 'done', at: 1000 },
      { session: 'claude:2', name: 'zodyvels · Claude', folder: '', text: 'Hata verdi', status: 'error', at: 2000 },
    ]);
    expect(out.some(r => r.text.includes('pnpm'))).toBe(false);
  });

  it('oturumu bilinmeyen kayıt yazılmaz', () => {
    expect(recallEntries([entry({ session: '' })], [])).toEqual([]);
  });

  it('oturum başına en yenisi, en yeniden eskiye, en çok 20', () => {
    const merged = mergeRecall([rec('a', 1), rec('b', 2)], [rec('a', 3)]);
    expect(merged.map(r => [r.session, r.at])).toEqual([
      ['a', 3],
      ['b', 2],
    ]);
    const many = mergeRecall([], Array.from({ length: 30 }, (_, i) => rec(`s${i}`, i)));
    expect(many).toHaveLength(RECALL_MAX);
    expect(many[0]!.session).toBe('s29');
  });
});
