import { describe, expect, it } from 'vitest';
import { noticeFor, type AgentEvent } from '../src/lib/notice';
import { nudgeFor, quietHour } from '../src/lib/nudge';
import { pick, TONE } from '../src/lib/tone';
import type { ApprovalRequest } from '../src/lib/types';

const request = (id: string, over: Partial<ApprovalRequest> = {}) =>
  ({ id, sessionId: 's', tool: 'claude', project: 'Demo', kind: 'permission', action: 'Komut', detail: '', actionable: true, createdAt: 0, ...over }) as ApprovalRequest;

describe('Z8 Zody dili', () => {
  it('aynı anahtar hep aynı cümleyi seçer', () => {
    expect(pick('a', TONE.done)).toBe(pick('a', TONE.done));
    expect(TONE.done).toContain(pick('xyz', TONE.done));
  });

  it('sıcak başlık Zody cümlesi, olgular alt satırda', () => {
    const done: AgentEvent = { key: 'k', session: 's1', kind: 'done', tool: 'claude', project: 'Demo', turnMs: 252_000, files: 3 };
    const n = noticeFor({ approvals: [], flash: done, doneSummary: true, warm: true });
    expect(TONE.done).toContain(n?.title);
    expect(n?.detail).toBe('Claude · Demo · 4 dk 12 sn · 3 dosya');
    expect(TONE.error).toContain(noticeFor({ approvals: [], flash: { ...done, kind: 'error' }, warm: true })?.title);
    expect(TONE.plan).toContain(noticeFor({ approvals: [request('p', { kind: 'plan' })], warm: true })?.title);
    expect(noticeFor({ approvals: [request('a')], warm: true, lateAfterMin: 10, now: 12 * 60_000 })?.title).toBe('12 dk oldu, hâlâ onayını bekliyorum');
    // Adadan karar verilemeyen istekte sade başlık kalır (ne yapılacağı net olsun).
    expect(noticeFor({ approvals: [request('i', { actionable: false })], warm: true })?.title).toBe('Araçta onay bekliyor');
  });
});

describe('Z8 dürtmeler', () => {
  const at = (h: number) => new Date(2026, 11, 7, h, 30);

  it('yalnız eşiklerde, sessiz saat dışında', () => {
    expect(nudgeFor({ doneToday: 3, now: at(14), lastAt: null, everyMin: 60 })?.title).toMatch(/3 iş/);
    expect(nudgeFor({ doneToday: 4, now: at(14), lastAt: null, everyMin: 60 })).toBeNull();
    expect(nudgeFor({ doneToday: 3, now: at(23), lastAt: null, everyMin: 60 })).toBeNull();
    expect(nudgeFor({ doneToday: 3, now: at(8), lastAt: null, everyMin: 60 })).toBeNull();
    expect(quietHour(at(9))).toBe(false);
  });

  it('saatte birden sık değil; ayar daha seyrek yapabilir', () => {
    const now = at(15);
    const ago = (min: number) => now.getTime() - min * 60_000;
    expect(nudgeFor({ doneToday: 5, now, lastAt: ago(59), everyMin: 60 })).toBeNull();
    expect(nudgeFor({ doneToday: 5, now, lastAt: ago(61), everyMin: 60 })).not.toBeNull();
    expect(nudgeFor({ doneToday: 5, now, lastAt: ago(90), everyMin: 120 })).toBeNull();
    expect(nudgeFor({ doneToday: 5, now, lastAt: ago(30), everyMin: 5 }), 'en sık saatte bir').toBeNull();
  });
});
