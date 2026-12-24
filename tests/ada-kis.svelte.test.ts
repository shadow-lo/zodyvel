// @vitest-environment ada
// Kış daveti gerçek ada kabuğuyla: kime ve ne zaman çıkar, Evet ve Hayır ne yapar, Noel ağacıyla çakışmaz.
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
import { WINTER_BYE_MS, WINTER_IDLE_MS, WINTER_SIZE, winterNext } from '../src/lib/winter';

const MIN = 60_000;
const DAY = '2026-12-28T12:00:00';
const OLD = '0.13.0';
context();
let s: IslandShell;
let stop = () => {};
let disk: Settings;
let quiet = false;
let away = false;
let dockOn = false;
let back: (() => void)[] = [];
let dockSet: unknown[] = [];

const wait = async (ms: number) => {
  await vi.advanceTimersByTimeAsync(ms);
  flushSync();
};
const emit = (event: string, payload: unknown) => {
  for (const run of [...(bus.on.get(event) ?? [])]) run(payload);
  flushSync();
};
function setup(at: string, island: Partial<Settings['island']> = {}, appearance: Partial<Settings['appearance']> = {}) {
  vi.useFakeTimers({ now: new Date(at) });
  quiet = away = dockOn = false;
  back = [];
  dockSet = [];
  disk = structuredClone({
    ...defaultSettings,
    island: { ...defaultSettings.island, welcomed: true, greet: false, lastSeenVersion: OLD, ...island },
    appearance: { ...defaultSettings.appearance, ...appearance },
  });
  bus.replies = {
    get_settings: () => structuredClone(disk),
    update_settings: ({ patch }) => {
      const p = patch as { island?: object; appearance?: object };
      Object.assign(disk.island, p.island ?? {});
      Object.assign(disk.appearance, p.appearance ?? {});
      return structuredClone(disk);
    },
    island_pointer_inside: () => false,
    system_quiet: () => quiet,
    sound_quiet: () => false,
    input_away: () => away,
    input_back: () => new Promise<void>(r => void back.push(r)),
    dock_pixel: ({ set }) => {
      if (set) dockSet.push(set);
      return dockOn;
    },
  };
}
async function open() {
  bus.on.clear();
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
afterEach(() => {
  stop();
  stop = () => {};
  vi.useRealTimers();
});
const look = () => [disk.appearance.layout, disk.appearance.pixelTone];
const before = [defaultSettings.appearance.layout, defaultSettings.appearance.pixelTone];
/** Güncelleme notu bitince davet gelir. */
const shown = async () => {
  await open();
  await wait(MIN);
  expect(s.winter.on).toBe(true);
};

describe('kime sorulur', () => {
  it('karar: ilk kurulum, kışı açık olan ve cevaplayan görmez', () => {
    const a = defaultSettings.appearance;
    expect(winterNext('', '', a)).toBe('done');
    expect(winterNext('', OLD, a)).toBe('due');
    expect(winterNext('due', '0.13.1', a)).toBe('due');
    expect(winterNext('done', OLD, a)).toBe('done');
    expect(winterNext('', OLD, { ...a, layout: 'pixel', pixelTone: 'winter' })).toBe('done');
  });

  it('güncelleyene güncelleme notundan sonra çıkar', async () => {
    setup(DAY);
    await open();
    expect(s.stage.on).toBe(true);
    expect(s.winter.on).toBe(false);
    await wait(MIN);
    expect(s.winter.on).toBe(true);
    expect(s.size).toEqual(WINTER_SIZE);
    expect(disk.island).toMatchObject({ lastSeenVersion: '0.13.1', winterAsk: 'due' });
  });

  it('ilk kurulumda ve sonraki açılışında çıkmaz', async () => {
    setup(DAY, { lastSeenVersion: '', welcomed: false });
    await open();
    s.greeter.finishTour();
    await wait(3 * MIN);
    expect(s.winter.on).toBe(false);
    expect(disk.island.winterAsk).toBe('done');
    stop();
    await open();
    await wait(3 * MIN);
    expect(s.winter.on).toBe(false);
  });

  it('görmeden kapatana sonraki açılışta çıkar; kış aylarının dışında çıkmaz', async () => {
    setup(DAY, { lastSeenVersion: '0.13.1', winterAsk: 'due' });
    await shown();
    stop();
    vi.useRealTimers();
    setup('2027-04-10T12:00:00');
    await open();
    await wait(3 * MIN);
    expect(s.winter.on).toBe(false);
  });
});

describe('cevap', () => {
  it('Evet: ada kış piksel olur, Dock’a haber gider, bir daha sorulmaz', async () => {
    setup(DAY);
    dockOn = true;
    await shown();
    expect(s.winter.dock).toBe(true);
    await s.winter.yes();
    flushSync();
    expect(look()).toEqual(['pixel', 'winter']);
    expect(dockSet).toEqual([true]);
    expect(disk.island.winterAsk).toBe('done');
    expect(s.winter.state).toBe('yes');
    expect(s.winter.on).toBe(true);
    await wait(WINTER_BYE_MS);
    expect(s.winter.on).toBe(false);
    stop();
    await open();
    await wait(3 * MIN);
    expect(s.winter.on).toBe(false);
  });

  it('Hayır: görünüm ve Dock değişmez, yeniden açılınca da sorulmaz', async () => {
    setup(DAY);
    await shown();
    s.winter.no();
    await wait(1000);
    expect(s.winter.on).toBe(false);
    expect(look()).toEqual(before);
    expect(dockSet).toEqual([]);
    stop();
    await open();
    await wait(3 * MIN);
    expect(s.winter.on).toBe(false);
  });

  it('ayar yazılamazsa Dock’a dokunulmaz ve söylenir', async () => {
    setup(DAY);
    await shown();
    bus.replies.update_settings = () => undefined;
    await s.winter.yes();
    expect(s.winter.state).toBe('failed');
    expect(dockSet).toEqual([]);
    await wait(WINTER_BYE_MS);
    expect(s.winter.on).toBe(false);
  });

  it('dokunulmazsa kendi kapanır; fare süreyi baştan başlatır', async () => {
    setup(DAY, { lastSeenVersion: '0.13.1', winterAsk: 'due' });
    await open();
    await wait(4100);
    expect(s.winter.on).toBe(true);
    await wait(WINTER_IDLE_MS - 5000);
    s.winter.touch();
    await wait(WINTER_IDLE_MS - 1000);
    expect(s.winter.on).toBe(true);
    await wait(2000);
    expect(s.winter.on).toBe(false);
    expect(look()).toEqual(before);
    expect(disk.island.winterAsk).toBe('done');
  });
});

describe('elle gösterme', () => {
  it('kış açık ve cevap verilmişken de çıkar; Hayır görünümü değiştirmez', async () => {
    setup(DAY, { lastSeenVersion: '0.13.1', winterAsk: 'done' }, { layout: 'pixel', pixelTone: 'winter' });
    await open();
    await wait(MIN);
    expect(s.winter.on).toBe(false);
    for (let i = 0; i < 2; i++) {
      emit('island://winter', undefined);
      await wait(50);
      expect(s.winter.on).toBe(true);
      s.winter.no();
      await wait(1000);
      expect(s.winter.on).toBe(false);
    }
    expect(look()).toEqual(['pixel', 'winter']);
  });
});

describe('önce gelenler', () => {
  it('tam ekranda çıkmaz, bitince çıkar', async () => {
    setup(DAY);
    quiet = true;
    await open();
    await wait(3 * MIN);
    expect(s.winter.on).toBe(false);
    quiet = false;
    await wait(MIN);
    expect(s.winter.on).toBe(true);
  });

  it('masada kimse yokken bekler', async () => {
    setup(DAY);
    away = true;
    await open();
    await wait(5 * MIN);
    expect(s.winter.on).toBe(false);
    away = false;
    back.splice(0).forEach(run => run());
    // Beklemiş güncelleme notu önce görünür.
    await wait(MIN);
    expect(s.winter.on).toBe(true);
  });

  it('onay, açılan ada ve tam ekran daveti yalnız örter', async () => {
    setup(DAY);
    await shown();
    data.approvals = [{ id: 'a1', kind: 'permission', actionable: true, project: 'zodyvel', tool: 'claude', sessionId: 'a', action: 'Komut', detail: '', questions: [], closedEarly: false, nativeOnly: false, files: [], always: null, createdAt: Date.now(), expiresAt: Date.now() + 10 * MIN } as unknown as ApprovalRequest];
    flushSync();
    await wait(100);
    expect(s.winter.on).toBe(false);
    expect(s.stage.card?.mood).toBe('attention');
    data.approvals = [];
    flushSync();
    await wait(2000);
    expect(s.winter.on).toBe(true);
    s.send({ type: 'toggle', tab: 'ai' });
    flushSync();
    expect(s.winter.on).toBe(false);
    s.send({ type: 'hide' });
    await wait(1000);
    expect(s.winter.on).toBe(true);
    emit('island://visibility', { visible: false });
    expect(s.winter.on).toBe(false);
    emit('island://visibility', { visible: true });
    await wait(1000);
    expect(s.winter.on).toBe(true);
  });

  it('diğer bildirimler davetin bitmesini bekler', async () => {
    setup(DAY);
    await shown();
    s.notices.show({ key: 'not:1', mood: 'done', title: 'Not', detail: '', tab: 'ai' }, 5000);
    await wait(2000);
    expect(s.winter.on).toBe(true);
    s.winter.no();
    await wait(2000);
    expect(s.stage.card?.key).toBe('not:1');
  });

  it('25 Aralık: önce davet, ağaç ondan en az bir dakika sonra', async () => {
    setup('2026-12-25T12:00:00');
    await shown();
    await wait(30_000);
    expect(s.tree.on).toBe(false);
    s.winter.no();
    await wait(55_000);
    expect(s.tree.on).toBe(false);
    await wait(MIN);
    expect(s.tree.on || disk.island.treeDay === '2026-12-25').toBe(true);
    expect(s.winter.on).toBe(false);
  });
});
