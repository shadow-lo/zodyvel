// @vitest-environment ada
// Arama yan hapı adada (shell/calls.svelte.ts): ne zaman görünür, ana hapı kaydırmaz, tıklanabilir alan, basış ve hata.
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
import { callBusy, callFault, liveCalls, pressCall } from '../src/lib/calls.svelte';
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

async function start(o: { dock?: boolean; now?: unknown; calls?: unknown; dot?: boolean; live?: boolean; minimal?: boolean } = {}) {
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
    calls_now: () => o.calls ?? [],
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

type Area = { x: number; y: number; w: number; h: number };
const CALL = { app: 'discord', name: null, people: null, since: null as number | null, mic: 'on', deaf: false, sure: true, can: ['mic', 'deaf', 'leave'] };
/** Bildirilen son alan; geçiş varsa sonunda kalan. */
const area = () => {
  const a = bus.calls.filter(([cmd]) => cmd === 'island_update').at(-1)![1] as Area & { settle: Area | null };
  return a.settle ?? a;
};

describe('yan hap', () => {
  it('arama gelince ana hapın sağında görünür, ana hap yerinden oynamaz, bitince alan geri küçülür', async () => {
    await start();
    const [size, inset, before] = [{ ...s.size }, { ...s.warm.inset }, area()];
    emit('calls://changed', [CALL]);
    expect(s.calls.at!.pill.x).toBe((740 + s.notch.base!.w) / 2 + 4);
    expect([s.size, s.warm.inset]).toEqual([size, inset]);
    expect(area().x).toBe(before.x);
    expect(area().x + area().w).toBe(s.calls.at!.pill.x + s.calls.at!.pill.w);
    emit('calls://changed', []);
    await wait(700);
    expect(s.calls.at).toBeNull();
    expect(area()).toMatchObject({ x: before.x, w: before.w, h: before.h });
  });

  it("gizli ada arama varken görünür; Dock'ta yalnız yan hap çizilir", async () => {
    await start({ live: false, calls: [CALL] });
    expect(s.notch.on).toBe(true);
    expect(s.calls.on).toBe(true);
    stop();
    await start({ dock: true, calls: [CALL] });
    expect(s.size).toEqual(HIDDEN);
    expect(s.calls.at!.pill.x).toBe(0);
    expect(area()).toMatchObject({ x: 0, w: s.calls.at!.pill.w, h: 27 });
  });

  it('ses göstergesi ve bildirim kartı sürerken kalır, ada açılınca gizlenir', async () => {
    await start({ calls: [CALL] });
    emit('volume://osd', { level: 40, muted: false });
    expect(s.calls.at!.pill.x).toBe((740 + s.notch.base!.w) / 2 + 4);
    await wait(2500);
    s.notices.winNote({ id: 1, app: 'Posta', aumid: '', title: 'Yeni ileti', body: 'Merhaba' });
    await wait(100);
    expect([s.stage.on, s.calls.on]).toEqual([true, true]);
    s.pick('music');
    await wait(700);
    expect(s.calls.on).toBe(false);
  });

  it('süre ilerler; başlangıç bilinmiyorsa yazılmaz ve sayaç kurulmaz', async () => {
    await start({ calls: [CALL] });
    expect(s.calls.time).toBe('');
    const idle = vi.getTimerCount();
    emit('calls://changed', [{ ...CALL, since: Date.now() - 5000 }]);
    await wait(2000);
    expect(s.calls.time).toBe('0:07');
    emit('calls://changed', []);
    await wait(1500);
    expect(vi.getTimerCount()).toBeLessThanOrEqual(idle);
  });

  it('kart üstüne gelince açılır, alan büyür; çıkınca ve "çıktı" olayı kaçınca kapanır', async () => {
    await start({ calls: [CALL] });
    s.calls.hover(true);
    await wait(300);
    expect(s.calls.open).toBe(true);
    expect(area().h).toBeGreaterThan(27 + 40);
    s.calls.hover(false);
    await wait(300);
    expect([s.calls.open, area().h]).toEqual([false, 27]);
    s.calls.hover(true);
    await wait(2000);
    expect(s.calls.open).toBe(false);
  });

  it('turuncu nokta bu arama için yanmaz, başka uygulama için yanar', async () => {
    await start({ calls: [CALL], now: [{ app: 'Discord', kind: 'mic', since: null }] });
    expect(s.privacy).toBeNull();
    emit('privacy://changed', [{ app: 'Zoom', kind: 'mic', since: null }]);
    expect(s.privacy).toBe('mic');
  });
});

describe('gelen arama', () => {
  const RING = { app: 'whatsapp', name: 'Deniz', can: ['accept', 'reject'] };

  it('kart ana hapın altında ortada çıkar, alan onu kapsar, arama kesilince gider', async () => {
    await start();
    const size = { ...s.size };
    emit('calls://ringing', [RING]);
    const ring = s.calls.ring!;
    expect([ring.x + ring.w / 2, ring.y >= s.notch.size!.h, s.size]).toEqual([370, true, size]);
    expect(area().y + area().h).toBe(ring.y + ring.h);
    expect(area().x).toBeLessThanOrEqual(ring.x);
    emit('calls://ringing', []);
    await wait(700);
    expect([s.calls.ring, area().h]).toEqual([null, size.h]);
  });

  it("gizli adada ve Dock'ta da çıkar, süren aramanın hapı kalır ama kartı açılmaz", async () => {
    await start({ live: false });
    emit('calls://ringing', [RING]);
    expect(s.calls.ring).not.toBeNull();
    stop();
    await start({ dock: true, calls: [CALL] });
    emit('calls://ringing', [RING]);
    const ring = s.calls.ring!;
    expect([ring.x, ring.y + ring.h]).toEqual([0, s.calls.at!.pill.y - 6]);
    s.calls.hover(true);
    await wait(500);
    expect(s.calls.open).toBe(false);
  });

  it('cevap bir kez gider; olmazsa sebep yazar', async () => {
    await start();
    emit('calls://ringing', [RING]);
    bus.replies.calls_action = () => {
      throw 'unsure';
    };
    await Promise.all([pressCall('whatsapp', 'accept'), pressCall('whatsapp', 'accept')]);
    expect(bus.calls.filter(([cmd]) => cmd === 'calls_action')).toEqual([['calls_action', { app: 'whatsapp', op: 'accept' }]]);
    expect(callFault('whatsapp')).toBe('unsure');
  });
});

describe('basış', () => {
  it('sürerken kilitli; yeni durum gelince açılır', async () => {
    await start({ calls: [CALL] });
    await pressCall('discord', 'mic');
    await pressCall('discord', 'mic');
    expect(bus.calls.filter(([cmd]) => cmd === 'calls_action')).toEqual([['calls_action', { app: 'discord', op: 'mic' }]]);
    expect(callBusy('discord')).toBe(true);
    emit('calls://changed', [{ ...CALL, mic: 'off' }]);
    expect(callBusy('discord')).toBe(false);
  });

  it('hatada eski durum gösterilmez, sebep yazar, sonra gerçek durum sorulur', async () => {
    await start({ calls: [CALL] });
    bus.replies.calls_action = () => {
      throw 'unsure';
    };
    await pressCall('discord', 'mic');
    flushSync();
    expect([callFault('discord'), liveCalls()[0]!.mic, liveCalls()[0]!.sure]).toEqual(['unsure', null, false]);
    await wait(1300);
    expect(liveCalls()[0]!.mic).toBe('on');
    await wait(3000);
    expect(callFault('discord')).toBeNull();
  });
});

describe('mesaj kartı', () => {
  const note = (id: number, body: string) => s.notices.winNote({ id, app: 'Discord', aumid: 'com.squirrel.Discord.Discord', title: 'Ali', body, msg: 'discord' });

  it('tek kartta toplanır, basınca yalnız uygulama açılır', async () => {
    await start();
    data.settings.messages = { on: true, discord: true, whatsapp: true, hideText: false };
    flushSync();
    note(1, 'bir');
    note(2, '<b>iki</b> https://ornek.test');
    await wait(100);
    expect(s.notices.entries).toHaveLength(1);
    expect(s.stage.card).toMatchObject({ title: 'Ali', detail: '<b>iki</b> https://ornek.test · +1 mesaj daha' });
    s.router.openNotch();
    expect(bus.calls.filter(([cmd]) => cmd === 'messages_open')).toEqual([['messages_open', { app: 'discord' }]]);
    expect(bus.calls.some(([cmd]) => cmd === 'notifs_open')).toBe(false);
  });

  it('ayar kapanınca bekleyen kart düşer', async () => {
    await start();
    data.settings.messages = { on: true, discord: true, whatsapp: true, hideText: false };
    flushSync();
    note(1, 'bir');
    data.settings.messages.on = false;
    flushSync();
    expect(s.notices.entries).toHaveLength(0);
  });
});
