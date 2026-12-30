// @vitest-environment ada
// Mikrofon ve kamera noktası adada (lib/privacy.svelte.ts, shell/): nerede çizilir, kart ne zaman açılır, ayar kapanınca söner.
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
import { HIDDEN } from '../src/island/levels';
import { IslandShell } from '../src/island/shell/shell.svelte';
import { context, data } from '../src/lib/store.svelte';
import { defaultSettings } from '../src/lib/types';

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
const MIC = [{ app: 'Zoom', kind: 'mic', since: null }];
const CAM = { app: 'Kamera', kind: 'camera', since: null };

async function start(o: { dock?: boolean; now?: unknown; dot?: boolean; live?: boolean; minimal?: boolean } = {}) {
  bus.replies = {
    get_settings: () =>
      structuredClone({
        ...defaultSettings,
        features: { ...defaultSettings.features, quickSearch: true },
        notch: { ...defaultSettings.notch, live: o.live ?? true, minimal: o.minimal ?? false },
        island: { ...defaultSettings.island, welcomed: true, greet: false, volumeOsd: true, privacyDot: o.dot ?? true },
      }),
    island_pointer_inside: () => false,
    island_place: () => o.dock ?? false,
    privacy_now: () => o.now ?? [],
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

describe('nokta', () => {
  it('ada açılmadan süren kullanım sorulur; biten kullanım 1 sn sonra söner', async () => {
    await start({ now: MIC });
    expect([s.privacy, s.privacyAt]).toEqual(['mic', 'pill']);
    emit('privacy://changed', [...MIC, CAM]);
    expect(s.privacy).toBe('both');
    emit('privacy://changed', []);
    expect(s.privacy).toBe('both');
    await wait(1000);
    expect([s.privacy, s.privacyAt]).toEqual([null, null]);
  });

  it('ayar kapanınca hemen söner, açık kalmaz', async () => {
    await start({ now: MIC });
    emit('settings://changed', { ...data.settings, island: { ...data.settings.island, privacyDot: false } });
    expect(s.privacy).toBeNull();
  });

  it('ayar kapalıyken çizilmez', async () => {
    await start({ dot: false });
    emit('privacy://changed', MIC);
    expect(s.privacyAt).toBeNull();
  });

  it("gizli ada (yalnız olunca, Dock'ta) nokta için görünür, sönünce yine gizlenir", async () => {
    for (const o of [{ live: false }, { dock: true }]) {
      await start(o);
      expect(s.notch.on).toBe(false);
      emit('privacy://changed', MIC);
      expect([s.notch.on, s.privacyAt]).toEqual([true, 'pill']);
      emit('privacy://changed', []);
      await wait(1000);
      expect(s.notch.on).toBe(false);
      if (o.dock) expect(s.size).toEqual(HIDDEN);
      stop();
    }
  });

  it('ses göstergesi, bildirim kartı ve arama sürerken köşede, açık adada üst çubukta', async () => {
    await start({ now: MIC });
    emit('volume://osd', { level: 40, muted: false });
    expect(s.privacyAt).toBe('corner');
    await wait(2500);
    expect(s.privacyAt).toBe('pill');
    s.notices.winNote({ id: 1, app: 'Posta', aumid: '', title: 'Yeni ileti', body: 'Merhaba' });
    await wait(100);
    expect([s.stage.on, s.privacyAt]).toEqual([true, 'corner']);
    s.pick('music');
    await wait(700);
    expect(s.privacyAt).toBe('bar');
    s.send({ type: 'search' });
    await wait(700);
    expect(s.privacyAt).toBe('corner');
  });
});

describe('kart', () => {
  it('noktanın üstünde açılır, adayı büyütür (kesilmez), çıkınca kapanır; ada ve ara boy açılmaz', async () => {
    await start({ now: MIC });
    const before = { ...s.size };
    s.cursor.notchHover('idle');
    s.cursor.privacyHover(true);
    await wait(3000);
    expect(s.island.level).toBe(0);
    expect(s.notch.peekKey).toBeNull();
    expect(s.notch.privacyCard).toBe(true);
    expect(s.size.w).toBeGreaterThan(236);
    expect(s.size.h).toBeGreaterThan(before.h + 30);
    expect(s.notch.base).toEqual(before);
    s.cursor.privacyHover(false);
    flushSync();
    expect(s.size).toEqual(before);
  });

  it('nokta sönünce açık kalmaz', async () => {
    await start({ now: MIC, minimal: true });
    s.cursor.privacyHover(true);
    await wait(500);
    expect(s.notch.privacyCard).toBe(true);
    emit('privacy://changed', []);
    await wait(1000);
    expect(s.notch.privacyOpen).toBe(false);
    emit('privacy://changed', MIC);
    expect(s.notch.privacyCard).toBe(false);
  });
});
