// @vitest-environment ada
// İlk kurulum: "Merhaba" hapı, kurulum listesi, bitince kapalı ada. Liste kapalı adada (seviye 0) durur.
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
import { IslandShell } from '../src/island/shell/shell.svelte';
import { SETUP_LIST } from '../src/lib/peek';
import { context, data } from '../src/lib/store.svelte';
import { defaultSettings, type Layout, type Settings } from '../src/lib/types';

context();
let s: IslandShell;
let stop = () => {};
let saved: Settings;
const wait = async (ms: number) => {
  await vi.advanceTimersByTimeAsync(ms);
  flushSync();
};
/** Rust'taki kayıt: diske yazılır, olay gider, en son yanıt gelir. */
const change = (island: Partial<Settings['island']>) => {
  saved = { ...saved, island: { ...saved.island, ...island } };
  for (const run of [...(bus.on.get('settings://changed') ?? [])]) run(structuredClone(saved));
  return structuredClone(saved);
};
const levels = () => bus.calls.filter(([cmd]) => cmd === 'island_update').map(([, a]) => a.level);

async function start(layout: Layout) {
  saved = structuredClone({ ...defaultSettings, island: { ...defaultSettings.island, welcomed: false }, appearance: { ...defaultSettings.appearance, layout } });
  bus.replies = {
    get_settings: () => structuredClone(saved),
    update_settings: async ({ patch }) => (await new Promise(r => setTimeout(r, 5)), change((patch as { island: Partial<Settings['island']> }).island)),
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
  // Liste açılınca kaydedilen ilk ayar (mor nokta): ayarlar olayı geldi, ada onu bir kez işledi.
  change({ setupPending: true });
  await wait(20);
}

beforeEach(() => {
  vi.useFakeTimers({ now: new Date('2026-12-31T12:00:00') });
  bus.on.clear();
  bus.calls.length = 0;
  localStorage.clear();
  Object.assign(data, { today: null, pausedMeters: [], agents: [], approvals: [], held: [], music: null, timerDone: null, eventDue: null, modeDone: null, minute: Date.now() });
});
afterEach(() => {
  stop();
  vi.useRealTimers();
});

describe('ilk kurulum', () => {
  // Rust yazma kipini yalnız açık ada kapanınca bitirir (island.rs `closed`): bu ekranların boy bildirimi seviye 0'dır.
  it('kurulum listesi kapalı adada açılır: boy bildirimlerinin hepsi seviye 0', async () => {
    await start('tabs');
    s.greeter.beginTour();
    await wait(700);
    expect(s.tour).toBe(true);
    expect(s.size).toEqual(SETUP_LIST);
    expect(new Set(levels())).toEqual(new Set([0]));
  });

  it.each(['tabs', 'cockpit'] as const)('biten kurulum kendiliğinden yeniden başlamaz (%s)', async layout => {
    await start(layout);
    s.greeter.beginTour();
    await wait(50);
    s.greeter.finishTour();
    flushSync();
    expect(s.greeter.greeting).toBeNull();
    await wait(50);
    expect(saved.island.welcomed).toBe(true);
    expect(s.greeter.greeting).toBeNull();
  });

  it('"Turu yeniden göster" kurulumu yine açar', async () => {
    await start('tabs');
    s.greeter.beginTour();
    s.greeter.finishTour();
    await wait(50);
    change({ welcomed: false });
    await wait(20);
    expect(s.greeter.greeting).toBe('oobe');
  });

  // "Sonra bitiririm" denen kurulum Kokpit'in göz atmasından sürer. Ada açık kalsaydı fare adadan çıkınca gelen
  // kapanış, ad yazılırken klavyeyi geri alırdı.
  it('"Kuruluma devam et" önce adayı kapatır, sonra listeyi açar', async () => {
    await start('cockpit');
    s.greeter.beginTour();
    await wait(50);
    s.greeter.finishTour();
    await wait(50);
    s.cursor.pointer('hover');
    await wait(700);
    expect(s.island.level).toBe(1);
    expect(s.setupLeft).toBeGreaterThan(0);

    bus.calls.length = 0;
    s.continueSetup();
    expect(s.tour).toBe(true);
    expect(levels()).toEqual([0]);

    await wait(700);
    s.cursor.onmouseleave();
    await wait(3000);
    expect(s.tour).toBe(true);
    expect(s.size).toEqual(SETUP_LIST);
    expect(new Set(levels())).toEqual(new Set([0]));
  });
});
