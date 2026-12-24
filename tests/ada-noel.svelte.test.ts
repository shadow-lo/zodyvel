// @vitest-environment ada
// 25 ve 26 Aralık'ın Noel ağacı gerçek ada kabuğuyla: açılıştan bir dakika sonra, gece yarısı, uyku dönüşü, tam ekran, günde bir kez.
import { afterEach, describe, expect, it, vi } from 'vitest';

const bus = vi.hoisted(() => ({
  on: new Map<string, Set<(p: unknown) => void>>(),
  calls: [] as string[],
  replies: {} as Record<string, (args: Record<string, unknown>) => unknown>,
}));
vi.mock('svelte', async () => {
  const path = 'svelte/internal/client';
  const client = (await import(/* @vite-ignore */ path)) as Record<string, unknown>;
  return { ...client, flushSync: client.flush };
});
vi.mock('@tauri-apps/api/app', () => ({ getVersion: async () => '0.13.1' }));
vi.mock('../src/lib/ipc', () => {
  const call = async (cmd: string, args: Record<string, unknown> = {}) => {
    bus.calls.push(cmd);
    return bus.replies[cmd]?.(args);
  };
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
import { IslandShell } from '../src/island/shell/shell.svelte';
import { context, data } from '../src/lib/store.svelte';
import { defaultSettings, type ApprovalRequest, type Settings } from '../src/lib/types';
import { TREE_MS, TREE_SIZE, TREE_STILL_MS, TREE_WAIT_MS } from '../src/lib/tree';

const MIN = 60_000;
context();
let s: IslandShell;
let stop = () => {};
/** "Diskteki" ayarlar: yeniden açılışta buradan okunur. */
let disk: Settings;
let quiet = false;
let away = false;
let back: (() => void) | null = null;

const emit = (event: string, payload: unknown) => {
  for (const run of [...(bus.on.get(event) ?? [])]) run(payload);
  flushSync();
};
const wait = async (ms: number) => {
  await vi.advanceTimersByTimeAsync(ms);
  flushSync();
};
const count = (cmd: string) => bus.calls.filter(c => c === cmd).length;

function setup(at: string, island: Partial<Settings['island']> = {}) {
  vi.useFakeTimers({ now: new Date(at) });
  quiet = away = false;
  back = null;
  disk = structuredClone({ ...defaultSettings, island: { ...defaultSettings.island, welcomed: true, greet: false, lastSeenVersion: '0.13.1', winterAsk: 'done', ...island } });
  bus.replies = {
    get_settings: () => structuredClone(disk),
    update_settings: ({ patch }) => {
      Object.assign(disk.island, (patch as { island?: object }).island ?? {});
      return structuredClone(disk);
    },
    island_pointer_inside: () => false,
    system_quiet: () => quiet,
    sound_quiet: () => false,
    input_away: () => away,
    input_back: () => new Promise<void>(r => (back = r)),
  };
}
/** Zodyvel açılır. */
async function open() {
  bus.on.clear();
  bus.calls.length = 0;
  localStorage.clear();
  Object.assign(data, { today: null, pausedMeters: [], agents: [], approvals: [], held: [], music: null, timerDone: null, eventDue: null, modeDone: null, minute: Date.now() });
  let mounted = () => {};
  const root = $effect.root(() => {
    s = new IslandShell();
    mounted = s.mount();
  });
  stop = () => (mounted(), root());
  await wait(50);
}
/** Zodyvel açılır ve bir dakika geçer. */
async function start(at: string, island: Partial<Settings['island']> = {}) {
  setup(at, island);
  await open();
  await wait(TREE_WAIT_MS);
}
afterEach(() => {
  stop();
  stop = () => {};
  vi.useRealTimers();
});

const NOON = '2026-12-25T12:00:00';
const approval = (): ApprovalRequest => ({ id: 'a1', kind: 'permission', actionable: true, project: 'zodyvel', tool: 'claude', sessionId: 'a', action: 'Komut', detail: '', questions: [], closedEarly: false, nativeOnly: false, files: [], always: null, createdAt: Date.now(), expiresAt: Date.now() + 10 * MIN }) as unknown as ApprovalRequest;

describe('günde bir kez', () => {
  it('açılıştan bir dakika sonra çıkar, günü yazar, süresi dolunca kendi kapanır', async () => {
    setup(NOON);
    await open();
    await wait(TREE_WAIT_MS - 2000);
    expect(s.tree.on).toBe(false);
    expect(count('system_quiet')).toBe(0);
    await wait(2000);
    expect(s.tree.on).toBe(true);
    expect(s.size).toEqual(TREE_SIZE);
    expect(disk.island.treeDay).toBe('2026-12-25');
    await wait(TREE_MS);
    expect(s.tree.on).toBe(false);
    expect(s.size).not.toEqual(TREE_SIZE);
    await wait(10 * MIN);
    expect(s.tree.on).toBe(false);
  });

  it('aynı gün yeniden açılınca çıkmaz', async () => {
    await start(NOON);
    await wait(TREE_MS + 1000);
    stop();
    await open();
    expect(s.tree.on).toBe(false);
    await wait(5 * MIN);
    expect(s.tree.on).toBe(false);
  });

  it('gün ayara yazılamazsa da aynı oturumda ikinci kez çıkmaz', async () => {
    setup(NOON);
    bus.replies.update_settings = () => undefined;
    await open();
    await wait(TREE_WAIT_MS);
    expect(s.tree.on).toBe(true);
    await wait(TREE_MS + 5 * MIN);
    expect(s.tree.on).toBe(false);
  });

  it('26’sında bir kez daha çıkar, 27’sinde çıkmaz', async () => {
    await start('2026-12-25T23:50:00');
    await wait(9 * MIN);
    expect(s.tree.on).toBe(false);
    await wait(2.5 * MIN);
    expect(disk.island.treeDay).toBe('2026-12-26');
    stop();
    vi.useRealTimers();
    await start('2026-12-27T09:00:00', { treeDay: '2026-12-25' });
    await wait(5 * MIN);
    expect(s.tree.on).toBe(false);
  });

  it('24 ve 27 Aralık’ta ve anahtar kapalıyken Windows’a hiçbir şey sorulmaz', async () => {
    for (const [at, island] of [['2026-12-24T12:00:00', {}], ['2026-12-27T12:00:00', {}], [NOON, { tree: false }]] as const) {
      await start(at, island);
      await wait(3 * MIN);
      expect(s.tree.on).toBe(false);
      expect(count('system_quiet')).toBe(0);
      stop();
      vi.useRealTimers();
    }
  });
});

describe('gece yarısı ve uyku', () => {
  it('bilgisayar açıkken gece yarısından bir iki dakika sonra çıkar', async () => {
    await start('2026-12-24T23:57:30');
    await wait(2 * MIN);
    expect(s.tree.on).toBe(false);
    await wait(MIN + 2000);
    expect(s.tree.on).toBe(true);
    expect(disk.island.treeDay).toBe('2026-12-25');
  });

  it('24’ünde uyuyup 25’inde uyanınca bir iki dakika içinde çıkar', async () => {
    await start('2026-12-24T22:00:00');
    vi.setSystemTime(new Date('2026-12-25T09:00:00'));
    await wait(2 * MIN);
    expect(s.tree.on).toBe(true);
  });

  it('masada kimse yoksa bekler, döndükten bir dakika sonra çıkar', async () => {
    setup('2026-12-25T03:00:00');
    away = true;
    await open();
    await wait(5 * MIN);
    expect(s.tree.on).toBe(false);
    expect(disk.island.treeDay).toBe('');
    away = false;
    back?.();
    await wait(TREE_WAIT_MS - 1000);
    expect(s.tree.on).toBe(false);
    await wait(1100);
    expect(s.tree.on).toBe(true);
  });

  it('masaya 27’sinde dönülürse çıkmaz', async () => {
    setup('2026-12-26T22:00:00');
    away = true;
    await open();
    await wait(TREE_WAIT_MS);
    expect(back).not.toBeNull();
    vi.setSystemTime(new Date('2026-12-27T09:00:00'));
    away = false;
    back?.();
    await wait(3 * MIN);
    expect(s.tree.on).toBe(false);
    expect(disk.island.treeDay).toBe('');
  });
});

describe('tam ekran ve önce gelenler', () => {
  it('Windows rahatsız edilmek istemezken çıkmaz ve gün yazılmaz; bitince çıkar', async () => {
    setup(NOON);
    quiet = true;
    await open();
    await wait(3 * MIN);
    expect(s.tree.on).toBe(false);
    expect(disk.island.treeDay).toBe('');
    quiet = false;
    await wait(MIN);
    expect(s.tree.on).toBe(true);
  });

  it('tam ekranda gizlenen ada ağacı hemen bitirir', async () => {
    await start(NOON);
    emit('island://visibility', { visible: false });
    expect(s.greeter.greeting).toBeNull();
    emit('island://visibility', { visible: true });
    await wait(2 * MIN);
    expect(s.tree.on).toBe(false);
  });

  it('gelen onay ağacı kapatır, kartı bekletmez', async () => {
    await start(NOON);
    data.approvals = [approval()];
    flushSync();
    await wait(100);
    expect(s.tree.on).toBe(false);
    expect(s.stage.card?.mood).toBe('attention');
  });

  it('diğer bildirimler ağacın bitmesini bekler, sonra çıkar', async () => {
    await start(NOON);
    s.notices.show({ key: 'not:1', mood: 'done', title: 'Not', detail: '', tab: 'ai' }, 5000);
    await wait(2000);
    expect(s.tree.on).toBe(true);
    expect(s.stage.on).toBe(false);
    await wait(TREE_MS);
    expect(s.tree.on).toBe(false);
    expect(s.stage.card?.key).toBe('not:1');
  });

  it('güncelleme sonrası ilk açılışta önce güncelleme notu, sonra ağaç', async () => {
    setup(NOON, { lastSeenVersion: '0.13.0' });
    await open();
    expect(s.stage.on).toBe(true);
    await wait(TREE_WAIT_MS);
    expect(s.stage.on).toBe(false);
    expect(s.tree.on).toBe(true);
    expect(disk.island).toMatchObject({ treeDay: '2026-12-25', lastSeenVersion: '0.13.1' });
  });

  it('açılış selamı yerinde kalır, ağaç sonra gelir', async () => {
    setup(NOON, { greet: true });
    await open();
    expect(s.greeter.greeting).toBe('hello');
    await wait(TREE_WAIT_MS);
    expect(s.greeter.greeting).toBe('tree');
  });

  it('ilk kurulumda önce tanışma, bitince ağaç', async () => {
    await start(NOON, { welcomed: false });
    expect(s.greeter.greeting).toBe('oobe');
    s.greeter.finishTour();
    await wait(50);
    expect(s.tree.on).toBe(true);
  });

  it('üzerine gelmek mini açmaz, tıklamak kapatır', async () => {
    await start(NOON);
    s.cursor.onmouseenter();
    await wait(1500);
    expect(s.island.level).toBe(0);
    expect(s.tree.on).toBe(true);
    s.greeter.endTree();
    flushSync();
    expect(s.tree.on).toBe(false);
  });
});

describe('Şimdi göster', () => {
  it('başka bir günde de çıkar, günü yazmaz', async () => {
    await start('2026-12-20T12:00:00');
    emit('island://tree', undefined);
    expect(s.tree.on).toBe(true);
    await wait(TREE_MS);
    expect(s.tree.on).toBe(false);
    expect(disk.island.treeDay).toBe('');
  });

  it('Animasyon Az: duran ağaç daha kısa', async () => {
    await start('2026-12-20T12:00:00', { motion: 'less' });
    emit('island://tree', undefined);
    await wait(TREE_STILL_MS - 100);
    expect(s.tree.on).toBe(true);
    await wait(200);
    expect(s.tree.on).toBe(false);
  });
});
