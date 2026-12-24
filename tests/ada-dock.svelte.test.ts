// @vitest-environment ada
// "Zody'yi Dock'ta aç" (Ayarlar › Dock): ada Dock'taki Zody'nin yanında durur, üstte bir şey kalmaz; Dock kapanınca üste döner.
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
import { HIDDEN, NOTCH } from '../src/island/levels';
import { IslandShell } from '../src/island/shell/shell.svelte';
import { context, data } from '../src/lib/store.svelte';
import { defaultSettings, type MeterState, type TodayData } from '../src/lib/types';
import { defaultModes } from '../src/lib/today';

const MIN = 60_000;
context();
let s: IslandShell;
let stop = () => {};
let day = new Date('2026-12-22T12:00:00').getTime();
const emit = (event: string, payload: unknown) => {
  for (const run of [...(bus.on.get(event) ?? [])]) run(payload);
  flushSync();
};
const wait = async (ms: number) => {
  await vi.advanceTimersByTimeAsync(ms);
  flushSync();
};
/** Süren bir Zodymetre: üstteki ada bunu hapta gösterir. */
const timer = () =>
  emit('today://changed', {
    events: [], todos: [], modes: defaultModes(), mode: null, reopen: [], nextId: 9,
    meters: [{ id: 1, name: 'Zodymetre', color: '', sound: false, minutes: 1, endsAt: Date.now() + MIN, leftMs: MIN, day: '', rounds: 0, doneMs: 0 } as MeterState],
  } as unknown as TodayData);
const areas = () => bus.calls.filter(([cmd]) => cmd === 'island_update').map(([, a]) => a);

async function start(dock: boolean, greet = false) {
  bus.replies = {
    get_settings: () => structuredClone({ ...defaultSettings, island: { ...defaultSettings.island, welcomed: true, greet, tree: false, volumeOsd: true } }),
    island_pointer_inside: () => false,
    island_place: () => dock,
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
afterEach(() => {
  stop();
  vi.useRealTimers();
});

describe("ada Dock'ta", () => {
  it('kapalıyken ekranda hiçbir şey yok: boştaki Zody, süren etkinlik ve selam çizilmez', async () => {
    await start(true, true);
    expect(s.size).toEqual(HIDDEN);
    timer();
    expect(s.notch.on).toBe(false);
    expect(s.size).toEqual(HIDDEN);
    expect(areas().at(-1)).toEqual({ level: 0, x: 0, y: 460, w: 0, h: 0, settle: null });
  });

  it("Zody'ye tıklayınca sol altta açılır, yeniden tıklayınca bütünüyle kapanır", async () => {
    await start(true);
    emit('island://shortcut', { action: 'toggle', id: null });
    await wait(700);
    expect(s.island.level).toBeGreaterThan(0);
    const open = areas().at(-1)!;
    expect(open.settle).toMatchObject({ x: 0, y: 460 - s.size.h, w: s.size.w, h: s.size.h });
    emit('island://shortcut', { action: 'toggle', id: null });
    await wait(700);
    expect(s.island.level).toBe(0);
    expect(areas().at(-1)!.settle).toMatchObject({ x: 0, y: 460, w: 0, h: 0 });
  });

  it("Dock'taki arama tuşu: özellik yeni açıldıysa ve ada tam ekran yüzünden gizliyse de arar, yeniden basınca kapanır", async () => {
    await start(false);
    emit('island://visibility', { visible: false });
    const press = () => emit('island://shortcut', { action: 'dockSearch', id: null });
    // Rust sırası (dock/mod.rs `dock_search`): önce ayar, sonra istek.
    emit('settings://changed', { ...data.settings, features: { ...data.settings.features, quickSearch: true } });
    press();
    await wait(700);
    expect(s.island).toMatchObject({ level: 1, search: true });
    expect(areas().at(-1)).toMatchObject({ level: 1 });
    press();
    await wait(700);
    expect(s.island.level).toBe(0);
    // Kısayol tam ekran uygulamanın üstünde eskisi gibi açmaz.
    emit('island://shortcut', { action: 'search', id: null });
    expect(s.island.level).toBe(0);
  });

  it('üstüne gelmek adayı açmaz', async () => {
    await start(true);
    s.cursor.pointer('stripEnter');
    s.cursor.notchHover('idle');
    await wait(3000);
    expect(s.island.level).toBe(0);
  });

  it('ses göstergesi orada çıkar, sonra kaybolur', async () => {
    await start(true);
    emit('volume://osd', { level: 40, muted: false });
    expect(s.size.w).toBeGreaterThan(0);
    await wait(2500);
    expect(s.size).toEqual(HIDDEN);
  });

  it('Dock kapanınca (çökünce) ada üste döner ve yerini yeniden bildirir', async () => {
    await start(true);
    timer();
    bus.calls.length = 0;
    emit('island://place', { dock: false });
    expect(s.notch.on).toBe(true);
    expect(s.warm.morph).toBe(0);
    expect(areas().at(-1)).toMatchObject({ level: 0, y: 0 });
    expect(areas().at(-1)!.w).toBeGreaterThan(0);
  });

  it('açıkken Dock kapanırsa ada açık kalır, üst ortaya geçer', async () => {
    await start(true);
    emit('island://shortcut', { action: 'toggle', id: null });
    await wait(700);
    emit('island://place', { dock: false });
    expect(s.island.level).toBeGreaterThan(0);
    expect(areas().at(-1)).toMatchObject({ x: (740 - s.size.w) / 2, y: 0, w: s.size.w, h: s.size.h });
    // Sonraki kapanış yine animasyonlu.
    emit('island://shortcut', { action: 'toggle', id: null });
    expect(s.warm.morph).toBeGreaterThan(0);
  });
});

describe('seçenek kapalıyken eski davranış', () => {
  it('şerit üstte durur, süren etkinlik hapta görünür', async () => {
    await start(false);
    expect(s.dock).toBe(false);
    timer();
    expect(s.notch.view.lead).toMatchObject({ kind: 'timer' });
    expect(areas().at(-1)).toMatchObject({ y: 0 });
    expect(s.size.w).toBeGreaterThan(NOTCH.w - 1);
  });
});
