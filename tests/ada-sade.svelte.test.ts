// @vitest-environment ada
// Sade renk ışığı ve hazır cümleler ada kabuğunda: ışık yalnız bu temanın kendi ekranlarında.
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

const bus = vi.hoisted(() => ({
  on: new Map<string, Set<(p: unknown) => void>>(),
  replies: {} as Record<string, (args: Record<string, unknown>) => unknown>,
  calls: [] as [string, Record<string, unknown>][],
}));
// Node, 'svelte' için sunucu sürümünü seçer; derlenen modüllerin kullandığı istemci sürümü verilir.
vi.mock('svelte', async () => {
  const path = 'svelte/internal/client';
  const client = (await import(/* @vite-ignore */ path)) as Record<string, unknown>;
  return { ...client, flushSync: client.flush };
});
vi.mock('@tauri-apps/api/app', () => ({ getVersion: async () => '0.0.0' }));
vi.mock('../src/lib/ipc', () => {
  const call = async (cmd: string, args: Record<string, unknown> = {}) => (bus.calls.push([cmd, args]), bus.replies[cmd]?.(args));
  return {
    inTauri: true,
    call,
    callOrThrow: call,
    callRaw: call,
    on: (event: string, run: (p: unknown) => void) => {
      const set = bus.on.get(event) ?? new Set();
      bus.on.set(event, set.add(run));
      return () => set.delete(run);
    },
  };
});

import { flushSync } from 'svelte';
import { chat, putDraft } from '../src/lib/chat.svelte';
import { fullestFive } from '../src/lib/limits';
import type { AgentSession, PlanAccount } from '../src/lib/types';
import { IslandShell } from '../src/island/shell/shell.svelte';
import { context, data } from '../src/lib/store.svelte';
import { defaultSettings } from '../src/lib/types';

const MIN = 60_000;
context();
let s: IslandShell;
let stop = () => {};
let day = new Date('2026-12-22T12:00:00').getTime();
const wait = async (ms: number) => {
  await vi.advanceTimersByTimeAsync(ms);
  flushSync();
};

async function start(layout: 'sade' | 'tabs') {
  bus.replies = {
    get_settings: () =>
      structuredClone({
        ...defaultSettings,
        appearance: { ...defaultSettings.appearance, layout },
        features: { ...defaultSettings.features, quickSearch: true },
        island: { ...defaultSettings.island, welcomed: true, greet: false },
      }),
    island_pointer_inside: () => false,
    island_place: () => false,
  };
  let mounted = () => {};
  const root = $effect.root(() => {
    s = new IslandShell();
    mounted = s.mount();
  });
  stop = () => (mounted(), root());
  await wait(50);
}

beforeEach(() => {
  vi.useFakeTimers({ now: (day += 24 * 60 * MIN) });
  bus.on.clear();
  bus.calls.length = 0;
  localStorage.clear();
  Object.assign(data, { today: null, pausedMeters: [], agents: [], approvals: [], held: [], music: null, timerDone: null, eventDue: null, modeDone: null, minute: Date.now() });
});
beforeEach(() => {
  vi.useFakeTimers({ now: (day += 24 * 60 * MIN) });
  bus.on.clear();
  bus.calls.length = 0;
  localStorage.clear();
  Object.assign(data, { today: null, pausedMeters: [], agents: [], approvals: [], held: [], music: null, timerDone: null, eventDue: null, modeDone: null, minute: Date.now() });
});
afterEach(() => {
  stop();
  vi.useRealTimers();
});

const agent = (status: AgentSession['status']) => ({ id: 'a', tool: 'claude', project: 'Web', status, statusSince: Date.now(), lastSeen: Date.now(), steps: [], todos: [], subagents: [], background: [] }) as unknown as AgentSession;
const open = (tab: Parameters<IslandShell['pick']>[0]) => {
  s.pick(tab);
  flushSync();
};

describe('renk ışığı adada', () => {
  it('Sade: konunun rengi; Ana sayfa, Mail ve kapalı adada yok', async () => {
    await start('sade');
    expect(s.glow).toBeNull();
    open('today');
    expect(s.glow?.am).toBe('var(--blue)');
    open('ai');
    expect(s.atHome).toBe(true);
    expect(s.glow).toBeNull();
    data.agents = [agent('done')];
    flushSync();
    expect(s.glow?.am).toBe('var(--st-done)');
    s.send({ type: 'search' });
    flushSync();
    expect(s.glow?.am).toBe('var(--accent-soft)');
  });
  it('Sekmeler: hiçbir ekranda ışık yok', async () => {
    await start('tabs');
    data.agents = [agent('running')];
    for (const t of ['today', 'ai', 'music', 'modes', 'zody'] as const) {
      open(t);
      expect(s.island.level, t).toBeGreaterThan(0);
      expect(s.glow, t).toBeNull();
    }
  });
});

it('hazır cümle yalnız yazılır, gönderilmez', () => {
  stop = () => {};
  const before = chat.messages.length;
  putDraft('Bugün ne var?');
  expect(chat.draft).toBe('Bugün ne var?');
  expect([chat.messages.length, chat.busy]).toEqual([before, false]);
});

it('limit sütunu: veri yoksa ya da eskiyse yok, varsa en dolu hesap', () => {
  stop = () => {};
  const now = Date.now();
  const account = (pct: number, at = now) => ({ slot: 1, label: '', dir: '', entry: 'cli', at, fiveHour: { pct, resetsAt: now + 3_600_000 }, sevenDay: null }) as PlanAccount;
  expect(fullestFive([], now)).toBeNull();
  expect(fullestFive([account(50, now - 48 * 3_600_000)], now)).toBeNull();
  expect(fullestFive([account(27), account(61)], now)?.left).toBe(39);
});
