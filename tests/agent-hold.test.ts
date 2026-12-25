import { describe, expect, it } from 'vitest';
import { deniedAct, deniedAgent, deniedBody, deniedLeft, holdName, jobKind, reachable } from '../src/lib/agent-hold';
import { rowStatus } from '../src/lib/agent-view';
import type { BackgroundTask, DeniedAction } from '../src/lib/types';

const job = (o: Partial<BackgroundTask> = {}): BackgroundTask => ({ id: 'b', kind: 'shell', name: 'Testler', open: false, since: 0, ...o });
const denied = (o: Partial<DeniedAction> = {}): DeniedAction => ({
  id: 1, action: 'Komut çalıştırmak istedi', detail: 'git push origin main', more: false, full: null, clipped: false, reason: 'Varsayılan dala gönderim', retry: true, at: 1, sub: false, sent: false, ...o,
});

describe('arkada süren işler', () => {
  it('tek işte adı, çoğunda sayı; açık kalan iş sayılmaz', () => {
    expect(holdName({ background: [job(), job({ id: 'c', open: true })] })).toBe('Testler');
    expect(holdName({ background: [job(), job({ id: 'c' })] })).toBe('2 iş');
    expect(holdName({ background: [job({ name: '  ' })] })).toBe('Adsız iş');
    expect([jobKind({ kind: 'subagent' }), jobKind({ kind: 'yeni' })]).toEqual(['alt ajan', 'iş']);
  });

  it('oturum satırı: sürerken "Arka planda", bitince açık kalanı ekler', () => {
    const base = { todos: [], statusSince: 0, background: [job(), job({ id: 'c' }), job({ id: 'd', open: true })] };
    expect(rowStatus({ ...base, status: 'running', holding: true }, 0)).toBe('Arka planda 2 iş');
    expect(rowStatus({ ...base, status: 'done', holding: false }, 4 * 60_000)).toBe('Bitti · 4 dk · 1 iş açık');
  });
});

describe('engellenen işlemler', () => {
  it('düğme: komutun tamamı görünmüyorsa önce "İncele"', () => {
    expect(deniedAct(denied(), true, true)).toBe('retry');
    expect(deniedAct(denied(), true, false)).toBe('inspect');
    expect(deniedAct(denied({ more: true }), true, true)).toBe('inspect');
    expect(deniedAct(denied({ clipped: true }), true, true)).toBe('inspect');
    expect(deniedAct(denied({ detail: 'rm a\u202eb' }), true, true)).toBe('inspect');
  });

  it('karar yoksa ya da oturuma yazılamıyorsa düğme yok; istenen "İletildi"', () => {
    expect(deniedAct(denied({ retry: false }), true, true)).toBeNull();
    expect(deniedAct(denied(), false, true)).toBeNull();
    expect(deniedAct(denied({ sent: true }), true, false)).toBe('sent');
  });

  it('ayrıntıda metnin tamamı gelmeden yeniden denenmez', () => {
    expect(deniedBody(denied({ more: true })).whole).toBe(false);
    expect(deniedBody(denied({ more: true, full: 'uzun komut' }))).toEqual({ text: 'uzun komut', whole: true });
    expect(deniedBody(denied({ clipped: true, full: 'uzun' })).whole).toBe(false);
  });

  it('işaret: en yeni görülmemiş engelin oturumu; örnek, görülen ve istenen sayılmaz', () => {
    const a = { id: 'a', demo: false, denied: [denied({ id: 1, at: 1 })] };
    const b = { id: 'b', demo: false, denied: [denied({ id: 2, at: 2 })] };
    const demo = { id: 'd', demo: true, denied: [denied({ id: 3, at: 9 })] };
    expect(deniedAgent([a, b, demo], new Set())?.id).toBe('b');
    expect(deniedAgent([a, b, demo], new Set([2]))?.id).toBe('a');
    expect(deniedAgent([demo, { ...a, denied: [denied({ sent: true })] }], new Set())).toBeNull();
    expect(deniedLeft({ denied: [denied(), denied({ id: 2, sent: true })] })).toHaveLength(1);
  });

  it('iletilebilir: çalışana not, boştakine ve arka planı bekleyene görev', () => {
    expect(reachable({ status: 'running', canNote: true, canTask: false })).toBe(true);
    expect(reachable({ status: 'running', canNote: false, canTask: true })).toBe(false);
    expect(reachable({ status: 'running', canNote: false, canTask: true, holding: true })).toBe(true);
    expect(reachable({ status: 'done', canNote: true, canTask: false })).toBe(false);
  });
});
