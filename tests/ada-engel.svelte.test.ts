// @vitest-environment ada
// 2B: otomatik modun engellediği işlem kapalı adada yalnız işaret olur; kart tıklayınca açılır.
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

const bus = vi.hoisted(() => ({ calls: [] as [string, unknown][], replies: {} as Record<string, () => unknown> }));
vi.mock('svelte', async () => {
  const path = 'svelte/internal/client';
  const client = (await import(/* @vite-ignore */ path)) as Record<string, unknown>;
  return { ...client, flushSync: client.flush };
});
vi.mock('@tauri-apps/api/app', () => ({ getVersion: async () => '0.0.0' }));
vi.mock('../src/lib/ipc', () => {
  const call = async (cmd: string, args: unknown = {}) => {
    bus.calls.push([cmd, args]);
    return bus.replies[cmd]?.();
  };
  return { inTauri: true, call, callOrThrow: call, callRaw: call, on: () => () => {} };
});

import { flushSync } from 'svelte';
import { IslandShell } from '../src/island/shell/shell.svelte';
import { context, data } from '../src/lib/store.svelte';
import { defaultSettings, type AgentSession, type DeniedAction } from '../src/lib/types';
import { DENIED_PAD, DENIED_ROW_H } from '../src/lib/notice-card';

context();
let s: IslandShell;
let stop: () => void;
let day = new Date('2026-12-24T12:00:00').getTime();
const wait = async (ms: number) => {
  await vi.advanceTimersByTimeAsync(ms);
  flushSync();
};
const denied = (id: number, o: Partial<DeniedAction> = {}): DeniedAction => ({
  id, action: 'Komut çalıştırmak istedi', detail: 'git push', more: false, full: null, clipped: false, reason: 'Varsayılan dala gönderim', retry: true, at: id, sub: false, sent: false, ...o,
});
const session = (o: Partial<AgentSession> = {}): AgentSession => ({
  id: 's1', tool: 'claude', project: 'api-sunucu', status: 'running', step: '', startedAt: Date.now(), lastSeen: Date.now(), demo: false, steps: [], app: null,
  statusSince: Date.now(), turnStartedAt: Date.now(), turnEndedAt: null, turnFiles: 0, changed: [], todos: [], lastReply: null, mode: null, folder: null, subagents: 0, notes: [], canNote: true, canTask: false, ...o,
});
const agents = (...list: AgentSession[]) => {
  data.agents = list;
  flushSync();
};

beforeEach(async () => {
  vi.useFakeTimers({ now: (day += 24 * 3_600_000) });
  bus.calls = [];
  bus.replies = { get_settings: () => structuredClone({ ...defaultSettings, island: { ...defaultSettings.island, welcomed: true, greet: false, tree: false } }), island_pointer_inside: () => false };
  localStorage.clear();
  Object.assign(data, { today: null, pausedMeters: [], agents: [], approvals: [], held: [], music: null, timerDone: null, eventDue: null, modeDone: null, minute: Date.now(), watched: null });
  let mounted = () => {};
  const root = $effect.root(() => {
    s = new IslandShell();
    mounted = s.mount();
  });
  stop = () => (mounted(), root());
  await wait(50);
});
afterEach(() => {
  stop();
  vi.useRealTimers();
});

describe('engellenen işlem işareti', () => {
  it('kart açmaz; basınca listeli kart çıkar, kapanınca işaret geri gelmez', async () => {
    agents(session({ denied: [denied(1)] }));
    await wait(300);
    expect(s.stage.card).toBeNull();
    expect(s.notch.view.notice).toMatchObject({ title: 'api-sunucu', detail: '1 işlem engellendi', denied: { session: 's1' } });
    s.router.openNotch('notice');
    await wait(50);
    expect(s.stage.card?.denied?.session).toBe('s1');
    expect(s.stage.size.h).toBe(92 + DENIED_ROW_H + DENIED_PAD);
    await wait(60_000);
    expect(s.stage.card).toBeNull();
    expect(s.notch.view.notice).toBeNull();
    // Yeni bir engel yeniden işaret olur; sayı bekleyen hepsi.
    agents(session({ denied: [denied(1), denied(2)] }));
    expect(s.notch.view.notice).toMatchObject({ detail: '2 işlem engellendi' });
  });

  it('kart açıkken yeni satır eklenir; engel kalmayınca kart kapanır', async () => {
    agents(session({ denied: [denied(1)] }));
    s.router.openNotch('notice');
    await wait(50);
    agents(session({ denied: [denied(1), denied(2)] }));
    expect(s.stage.size.h).toBe(92 + 2 * DENIED_ROW_H + DENIED_PAD);
    expect(s.stage.card?.detail).toBe('2 işlem engellendi');
    agents(session({ denied: [] }));
    expect(s.stage.card?.detail).toBe('2 işlem engellendi');
    await wait(500);
    expect(s.stage.card).toBeNull();
  });

  it('"Yeniden denesin" yalnız isteği iletir', async () => {
    agents(session({ denied: [denied(7)] }));
    expect(await s.router.retryDenied('s1', 7)).toBeNull();
    expect(bus.calls).toContainEqual(['agents_denied_retry', { session: 's1', id: 7 }]);
    expect(await s.router.retryDenied('yok', 7)).toBeTruthy();
  });
});

describe('arka plan işi beklenirken', () => {
  it('kart çıkmaz, noktalar kıpırdamadan yanar; iş bitince "Bitti" bir kez gelir', async () => {
    agents(session());
    await wait(50);
    const background = [{ id: 'b', kind: 'shell', name: 'Testler', open: false, since: Date.now() }];
    agents(session({ holding: true, background }));
    await wait(1_000);
    expect(s.stage.card).toBeNull();
    expect(s.notch.view.lead).toMatchObject({ hold: true, who: 'Testler' });
    agents(session({ status: 'done', turnEndedAt: Date.now() }));
    await wait(100);
    expect(s.stage.card).toMatchObject({ mood: 'done', ai: { session: 's1' } });
    await wait(60_000);
    expect(s.stage.card).toBeNull();
  });
});
