// @vitest-environment ada
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

const bus = vi.hoisted(() => ({
  on: new Map<string, Set<(p: unknown) => void>>(),
  /** Komut cevapları; yoksa undefined. */
  replies: {} as Record<string, (args: Record<string, unknown>) => unknown>,
}));
// Node, 'svelte' için sunucu sürümünü seçer; derlenen modüllerin kullandığı istemci sürümü verilir.
vi.mock('svelte', async () => {
  const path = 'svelte/internal/client';
  const client = (await import(/* @vite-ignore */ path)) as Record<string, unknown>;
  return { ...client, flushSync: client.flush };
});
vi.mock('@tauri-apps/api/app', () => ({ getVersion: async () => '0.0.0' }));
vi.mock('../src/lib/ipc', () => {
  const call = async (cmd: string, args: Record<string, unknown> = {}) => bus.replies[cmd]?.(args);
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
import { context, data, todayApply } from '../src/lib/store.svelte';
import { holdEnd, remote } from '../src/lib/remote.svelte';
import { defaultSettings, type ApprovalRequest, type MeterState, type TodayData } from '../src/lib/types';
import { defaultModes } from '../src/lib/today';
import { justPaused, PAUSED_LINGER_MS } from '../src/lib/live';
import { WATER_DONE_MS, WATER_SHOW_MS, waterToast } from '../src/lib/water';
import { LONG_HOLD_MS } from '../src/lib/notice-queue';
import { END_HOLD_MS } from '../src/lib/remote';

const MIN = 60_000;
const meter = (o: Partial<MeterState> = {}): MeterState => ({ id: 1, name: 'Zodymetre', color: '', sound: false, minutes: 1, endsAt: null, leftMs: MIN, day: '', rounds: 0, doneMs: 0, ...o });
const today = (meters: MeterState[], o: Partial<TodayData> = {}): TodayData => ({ events: [], todos: [], meters, modes: defaultModes(), mode: null, reopen: [], nextId: 9, ...o }) as TodayData;

// Ortak bağlam uygulamada bir kez kurulur; kabuklardan bağımsız dursun diye ilk kabuktan önce istenir.
context();
let s: IslandShell;
let stop: () => void;
/** Saniye sayacı testler arasında da ileri gider: her test bir sonraki günde başlar. */
let day = new Date('2026-12-22T12:00:00').getTime();
const emit = (event: string, payload: unknown) => {
  for (const run of [...(bus.on.get(event) ?? [])]) run(payload);
  flushSync();
};
const wait = async (ms: number) => {
  await vi.advanceTimersByTimeAsync(ms);
  flushSync();
};
const run = (id = 1) => emit('today://changed', today([meter({ id, endsAt: Date.now() + MIN })]));
const pause = (left = 59_000, id = 1) => emit('today://changed', today([meter({ id, leftMs: left })]));

beforeEach(async () => {
  vi.useFakeTimers({ now: (day += 24 * 60 * MIN) });
  bus.on.clear();
  bus.replies = { get_settings: () => structuredClone({ ...defaultSettings, island: { ...defaultSettings.island, welcomed: true, greet: false, tree: false } }), island_pointer_inside: () => false };
  localStorage.clear();
  Object.assign(data, { today: null, pausedMeters: [], agents: [], approvals: [], held: [], music: null, timerDone: null, eventDue: null, modeDone: null, minute: Date.now() });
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

const card = () => s.stage.card;
const HOUR = 60 * MIN;

describe('duraklatılan Zodymetre çentikte takılı kalmaz', () => {
  it("dock'tan duraklatılınca hap kısa süre kalır, sonra kalkar", async () => {
    run();
    expect(s.notch.view.lead).toMatchObject({ kind: 'timer', running: true });
    pause();
    expect(s.notch.view.lead).toMatchObject({ kind: 'timer', detail: 'duraklatıldı' });
    await wait(PAUSED_LINGER_MS - 200);
    expect(s.notch.view.lead).toMatchObject({ detail: 'duraklatıldı' });
    await wait(400);
    expect(s.notch.view.lead).toBeNull();
    expect(data.today?.meters[0]?.leftMs).toBe(59_000);
  });

  it('yeniden açılışta duraklatılmış sayaç çentiğe çıkmaz; sürdürülünce çıkar', async () => {
    pause();
    expect(s.notch.view.lead).toBeNull();
    run();
    expect(s.notch.view.lead).toMatchObject({ kind: 'timer', running: true });
  });

  it('sürdürülen sayaç eski süreyle kaybolmaz; sıfırlanan hemen kalkar', async () => {
    run();
    pause();
    await wait(PAUSED_LINGER_MS / 2);
    run();
    await wait(PAUSED_LINGER_MS);
    expect(s.notch.view.lead).toMatchObject({ running: true });
    pause();
    pause(MIN);
    expect(s.notch.view.lead).toBeNull();
  });

  it('art arda basınca süre son duraklatmadan sayılır', async () => {
    for (let i = 0; i < 6; i++) {
      run();
      await wait(120);
      pause(59_000 - i);
      await wait(120);
    }
    await wait(PAUSED_LINGER_MS - 400);
    expect(s.notch.view.lead).toMatchObject({ detail: 'duraklatıldı' });
    await wait(500);
    expect(s.notch.view.lead).toBeNull();
  });

  it('mini penceresi açıkken kalkmaz, kapanınca kalkar', async () => {
    run();
    pause();
    s.notch.peekKey = 'timer:1';
    bus.replies.island_pointer_inside = () => true;
    await wait(MIN);
    expect(s.notch.view.lead).toMatchObject({ detail: 'duraklatıldı' });
    s.notch.peekKey = null;
    await wait(20);
    expect(s.notch.view.lead).toBeNull();
  });

  it('komutun geç gelen eski yanıtı yeni hâli ezmez', async () => {
    run();
    let answer = (_: unknown) => {};
    bus.replies.today_apply = () => new Promise(done => (answer = done));
    const old = today([meter({ endsAt: Date.now() + MIN })]);
    void todayApply({ op: 'pause_meter', id: 1 } as unknown as Parameters<typeof todayApply>[0]);
    await wait(10);
    pause();
    answer(old);
    await wait(PAUSED_LINGER_MS + 100);
    expect(data.today?.meters[0]?.endsAt).toBeNull();
    expect(s.notch.view.lead).toBeNull();
  });

  it('dolan sayaç duraklatılmış sayılmaz', () => {
    expect(justPaused([meter({ endsAt: 5 })], [meter({ leftMs: 0 })])).toEqual([]);
    expect(justPaused([meter({ endsAt: 5 })], [meter({ leftMs: 40 })])).toEqual([1]);
    expect(justPaused([], [meter({ leftMs: 40 })])).toEqual([]);
  });
});

describe('su kartı', () => {
  const water = () => s.notices.show(waterToast(new Date(), 2, 8, 9, 21), WATER_SHOW_MS);
  beforeEach(async () => {
    data.settings.features.water = true;
    await wait(20);
  });

  it("kart açıkken dock'tan su eklenince teşekkür edip kapanır", async () => {
    water();
    await wait(400);
    expect(card()?.finish).toMatchObject({ kind: 'water', glasses: 2 });
    emit('water://changed', 3);
    await wait(20);
    expect(card()?.finish).toMatchObject({ glasses: 3, drank: true });
    await wait(WATER_DONE_MS + 1500);
    expect(card()).toBeNull();
    expect(s.notices.entries).toHaveLength(0);
  });

  it('art arda basınca süre uzamaz; sayı azalınca kart değişmez', async () => {
    water();
    await wait(400);
    emit('water://changed', 1);
    expect(card()?.finish).not.toMatchObject({ drank: true });
    for (let n = 3; n < 9; n++) {
      emit('water://changed', n);
      await wait(100);
    }
    await wait(WATER_DONE_MS + 1000);
    expect(card()).toBeNull();
  });

  it('karttaki "İçtim" bir kez sayar ve kapanır', async () => {
    let n = 2;
    bus.replies.water_log = () => (emit('water://changed', ++n), n);
    water();
    await wait(400);
    await s.notices.waterAction('drink');
    await s.notices.waterAction('drink');
    expect(n).toBe(3);
    await wait(WATER_DONE_MS + 1500);
    expect(card()).toBeNull();
  });

  it('"Geri al" bardağı siler ve hatırlatma saatini geri döndürür', async () => {
    let n = 2;
    bus.replies.water_log = ({ delta }) => (emit('water://changed', (n += delta as number)), n);
    localStorage.setItem('zodyvel.waterAt', '1000');
    water();
    await wait(400);
    await s.notices.waterAction('undo');
    expect(n, 'içmeden geri alınmaz').toBe(2);
    await s.notices.waterAction('drink');
    expect(Number(localStorage.getItem('zodyvel.waterAt'))).toBeGreaterThan(1000);
    await s.notices.waterAction('undo');
    expect(n).toBe(2);
    expect(localStorage.getItem('zodyvel.waterAt')).toBe('1000');
    await wait(1500);
    expect(card()).toBeNull();
  });

  it('yeniden açılınca ilk hareket "geri al" ise bardak içilmiş sayılmaz', async () => {
    data.settings.features.water = false;
    await wait(20);
    bus.replies.water_get = () => 5;
    localStorage.setItem('zodyvel.waterAt', '1000');
    data.settings.features.water = true;
    await wait(20);
    emit('water://changed', 4);
    expect(localStorage.getItem('zodyvel.waterAt')).toBe('1000');
    emit('water://changed', 5);
    expect(Number(localStorage.getItem('zodyvel.waterAt'))).toBeGreaterThan(1000);
  });

  it('geride kalınca bir kez hatırlatır; "15 dk sonra" yeniden sorar, hedef dolunca susar', async () => {
    let reads = 0;
    let n = 1;
    bus.replies.water_get = () => (reads++, n);
    const noon = new Date(Date.now());
    noon.setHours(15, 0, 0, 0);
    vi.setSystemTime(noon);
    localStorage.removeItem('zodyvel.waterAt');
    emit('water://changed', n);
    localStorage.removeItem('zodyvel.waterAt');
    localStorage.removeItem('zodyvel.nudgeAt');
    await wait(50 * MIN);
    expect(card()).toBeNull();
    await wait(20 * MIN);
    const asked = () => Number(localStorage.getItem('zodyvel.waterAt'));
    const first = asked();
    expect(first).toBeGreaterThan(noon.getTime());
    water();
    await wait(400);
    await s.notices.waterAction('later');
    await wait(17 * MIN);
    expect(asked()).toBeGreaterThan(first);
    expect(asked() - first).toBeLessThan(40 * MIN);
    emit('water://changed', (n = 8));
    const drank = asked();
    await wait(3 * 60 * MIN);
    expect(asked(), 'hedef doldu').toBe(drank);
    expect(reads).toBeLessThanOrEqual(1);
  });

  it('sırada bekleyen hatırlatma su içilince düşer; modül kapanınca kart kalkar', async () => {
    s.notices.show({ key: 'x:1', mood: 'idle', title: 'x', detail: '', tab: 'ai' }, 4000);
    water();
    await wait(400);
    emit('water://changed', 3);
    expect(s.notices.entries.map(e => e.id)).toEqual(['x:1']);
    await wait(6000);
    water();
    await wait(400);
    expect(card()?.finish?.kind).toBe('water');
    data.settings.features.water = false;
    await wait(1500);
    expect(card()).toBeNull();
  });
});

describe('Zodymetre bitti kartı ve plan', () => {
  const finish = () => {
    emit('today://changed', today([meter({ leftMs: 0 })]));
    emit('today://timer-done', { id: 1, name: 'Zodymetre', color: '', minutes: 1, rounds: 1, totalMs: MIN });
  };

  it('cevaplanana kadar durur', async () => {
    run();
    finish();
    await wait(HOUR);
    expect(card()?.finish?.kind).toBe('meter');
  });

  it.each([
    ['yeniden başlatılınca', () => run()],
    ['sıfırlanınca', () => pause(MIN)],
    ['silinince', () => emit('today://changed', today([]))],
  ])('sayaç başka yerden %s kalkar', async (_, act) => {
    run();
    finish();
    await wait(LONG_HOLD_MS + 1000);
    expect(card()?.finish?.kind).toBe('meter');
    act();
    await wait(1500);
    expect(card()).toBeNull();
    expect(data.timerDone).toBeNull();
    expect(s.notices.entries).toHaveLength(0);
  });

  it('silinen planın gözleri kalkar, duranınki kalır', async () => {
    const plan = { id: 4, title: 'Toplantı', date: '2026-12-22', time: '12:00' };
    const events = [plan] as unknown as TodayData['events'];
    emit('today://changed', today([], { events }));
    emit('today://event-due', { id: 4, title: 'Toplantı', time: '12:00', more: 0 });
    await wait(HOUR);
    expect(s.notices.notice?.key).toMatch(/^event:/);
    emit('today://changed', today([]));
    await wait(1500);
    expect(s.notices.notice).toBeNull();
    expect(data.eventDue).toBeNull();
  });
});

describe('kaynağı kapanan bildirimler', () => {
  it('AI modülü kapanınca bekleyen sonuç bırakılır', async () => {
    const held = { key: 'h1', session: 'a', kind: 'done', tool: 'codex', project: 'p', turnMs: null, files: 2 } as unknown as (typeof data.held)[number];
    data.settings.features.resultHold = true;
    data.held = [held];
    await wait(50);
    expect(s.notices.notice?.finish?.kind).toBe('result');
    data.settings.modules.agents = false;
    await wait(1500);
    expect(s.notices.notice).toBeNull();
    expect(data.held).toHaveLength(0);
  });

  it('Windows bildirimi süresinde kapanır; uygulamanın seçimi kalkınca hemen düşer', async () => {
    const app = { id: 'Mail.App', name: 'Mail' } as unknown as NonNullable<typeof data.settings.winNotes>['apps'][number];
    data.settings.winNotes = { on: true, apps: [app] };
    await wait(20);
    const note = (id: number) => s.notices.winNote({ id, app: 'Mail', aumid: 'mail.app', title: 'a', body: 'b' } as unknown as Parameters<typeof s.notices.winNote>[0]);
    note(1);
    await wait(8000);
    expect(card()).toBeNull();
    note(2);
    note(3);
    await wait(400);
    expect(s.notices.entries).toHaveLength(2);
    data.settings.winNotes = { on: true, apps: [] };
    await wait(1500);
    expect(card()).toBeNull();
    expect(s.notices.entries).toHaveLength(0);
  });
});

describe('fare, tam ekran ve ada', () => {
  const note = () => s.notices.show({ key: 'n:1', mood: 'idle', title: 'x', detail: '', tab: 'ai' }, 4000);

  it('"çıktı" olayı gelmese de kart kapanır; fare gerçekten üstündeyse bekler', async () => {
    let inside = true;
    bus.replies.island_pointer_inside = () => inside;
    note();
    await wait(400);
    s.stage.enter();
    await wait(MIN);
    expect(card()?.key).toBe('n:1');
    inside = false;
    await wait(8000);
    expect(card()).toBeNull();
  });

  it('tam ekranda süre durur, dönünce kapanır', async () => {
    note();
    await wait(400);
    emit('island://visibility', { visible: false });
    await wait(MIN);
    expect(s.notices.entries).toHaveLength(1);
    emit('island://visibility', { visible: true });
    await wait(6000);
    expect(card()).toBeNull();
    expect(s.notices.entries).toHaveLength(0);
  });

  it('ada açılıp kapanınca bildirim kaldığı yerden sürer ve kapanır', async () => {
    note();
    await wait(400);
    s.send({ type: 'tab', tab: 'shelf' });
    await wait(MIN);
    expect(card()).toBeNull();
    s.send({ type: 'escape' });
    await wait(100);
    s.send({ type: 'escape' });
    await wait(8000);
    expect(s.island.level).toBe(0);
    expect(s.notices.entries).toHaveLength(0);
    expect(card()).toBeNull();
  });

  it('"çıktı" olayı kaçan açık ada kapanır', async () => {
    s.cursor.pointer('hover');
    await wait(100);
    expect(s.island.level).toBeGreaterThan(0);
    await wait(20_000);
    expect(s.island.level).toBe(0);
  });

  it('uzaktan kontrol bitiş kartı fare "çıktı" olayı gelmese de kapanır', async () => {
    emit('remote://state', { state: 'ended', active: false });
    expect(remote.endShown).toBe(true);
    holdEnd(true);
    bus.replies.island_pointer_inside = () => true;
    await wait(END_HOLD_MS * 3);
    expect(remote.endShown).toBe(true);
    bus.replies.island_pointer_inside = () => false;
    await wait(END_HOLD_MS + 100);
    expect(remote).toMatchObject({ endShown: false, holding: false });
  });
});

describe('yanıt bekleyen AI onayı', () => {
  const ask = (o: Partial<ApprovalRequest> = {}): ApprovalRequest => ({ id: 'r1', sessionId: 'a', tool: 'codex', project: 'p', kind: 'permission', action: 'Komut', detail: '', questions: [], createdAt: Date.now(), expiresAt: null, actionable: true, closedEarly: false, nativeOnly: false, files: [], always: null, ...o }) as ApprovalRequest;

  it('kendiliğinden kapanmaz: saatler sonra, tam ekrandan ve başka bildirimlerden sonra da durur', async () => {
    data.approvals = [ask()];
    await wait(400);
    expect(card()?.key).toBe('r1');
    run();
    pause();
    s.notices.show({ key: 'n:1', mood: 'idle', title: 'x', detail: '', tab: 'ai' }, 4000);
    emit('island://visibility', { visible: false });
    await wait(MIN);
    emit('island://visibility', { visible: true });
    await wait(3 * HOUR);
    expect(s.notices.request?.id).toBe('r1');
    expect(card()?.key.startsWith('r1')).toBe(true);
    data.approvals = [];
    await wait(8000);
    expect(card()).toBeNull();
  });

  it('küçültülünce hapta bekler, basınca kart geri gelir; sıradaki kart çıkabilir', async () => {
    data.approvals = [ask({ expiresAt: Date.now() + 90_000 })];
    await wait(400);
    s.notices.shrink();
    await wait(600);
    expect(card()).toBeNull();
    expect(s.notch.view.notice).toMatchObject({ title: 'p bekliyor', small: { id: 'r1' } });
    s.notices.show({ key: 'n:1', mood: 'idle', title: 'x', detail: '', tab: 'ai' }, 4000);
    await wait(200);
    expect(card()?.key).toBe('n:1');
    await wait(6000);
    expect(card()).toBeNull();
    s.router.openNotch('notice');
    await wait(200);
    expect(s.island.level).toBe(0);
    expect(card()?.key).toBe('r1');
    data.approvals = [];
    await wait(8000);
    expect(card()).toBeNull();
    expect(s.notch.view.notice).toBeNull();
  });

  it('Rahatsız etme açıkken hiç kart çıkmaz; onay küçük bekler, kapanınca hepsi gelir', async () => {
    let on = true;
    bus.replies.sound_quiet = () => on;
    const seen = new Set<string>();
    const watch = async (ms: number) => {
      for (let t = 0; t < ms; t += 50) {
        await wait(50);
        if (card()) seen.add(card()!.key);
      }
    };
    data.approvals = [ask({ expiresAt: Date.now() + 90_000 })];
    s.notices.show({ key: 'n:1', mood: 'idle', title: 'x', detail: '', tab: 'ai' }, 4000);
    await watch(3000);
    expect([...seen]).toEqual([]);
    expect(s.notices.parked).toBe(1);
    expect(s.notch.view.notice?.small?.id).toBe('r1');
    // Basılan tuşun cevabı yine görünür.
    s.notices.note('Bekleyen onay yok', '');
    await watch(4000);
    expect([...seen]).toEqual([expect.stringMatching(/^jump:/)]);
    // Kullanıcı hapa basınca onay kartı açılır.
    s.router.openNotch('notice');
    await wait(300);
    expect(card()?.key).toBe('r1');
    data.approvals = [];
    await wait(1500);
    expect(card()).toBeNull();
    on = false;
    await wait(16_000);
    expect(s.notices.quiet).toBe(false);
    await wait(8000);
    expect(s.notices.entries).toHaveLength(0);
    expect(card()).toBeNull();
  });

  it('masada kimse yokken kart yerinde kalır, dönünce süresi başlar ve sıra yürür', async () => {
    let away = true;
    let back = () => {};
    bus.replies.input_away = () => away;
    bus.replies.input_back = () => new Promise<void>(done => (back = done));
    s.notices.show({ key: 'n1:1', mood: 'idle', title: 'x', detail: '', tab: 'ai' }, 4000);
    s.notices.show({ key: 'n2:1', mood: 'idle', title: 'y', detail: '', tab: 'ai' }, 4000);
    await wait(120_000);
    expect(card()?.key).toBe('n1:1');
    expect(s.notices.waiting).toBe(1);
    away = false;
    back();
    await wait(2000);
    expect(card()?.key).toBe('n1:1');
    await wait(4000);
    expect(card()?.key).toBe('n2:1');
    await wait(6000);
    expect(card()).toBeNull();
    expect(s.notices.entries).toHaveLength(0);
  });

  it('yazarken kart yerinde kalır, gelen onay sırada bekler', async () => {
    s.notices.show({ key: 'n:1', mood: 'done', title: 'x', detail: '', tab: 'ai', ai: { session: 'a', project: 'p', meta: '', said: '' } }, 4000);
    await wait(400);
    s.stage.mode = 'write';
    data.approvals = [ask()];
    await wait(MIN);
    expect(card()?.key).toBe('n:1');
    expect(s.stage.request).toBeNull();
    s.stage.mode = 'card';
    await wait(400);
    expect(card()?.key).toBe('r1');
  });

  it('sıra listesi: öne al, sıradakileri geç, fare çıkınca toplanır', async () => {
    const note = (i: number) => s.notices.show({ key: `k${i}:1`, mood: 'idle', title: `x${i}`, detail: '', tab: 'ai' }, 4000);
    bus.replies.island_pointer_inside = () => true;
    [1, 2, 3].forEach(note);
    await wait(400);
    s.stage.enter();
    s.stage.mode = 'list';
    await wait(5000);
    expect(s.notices.rows.map(r => r.who)).toEqual(['x2', 'x3']);
    expect(s.stage.size.h).toBeGreaterThan(s.stage.face.h);
    s.notices.front('k3:1');
    await wait(100);
    expect([card()?.key, s.stage.mode]).toEqual(['k3:1', 'card']);
    s.stage.mode = 'list';
    s.notices.skip();
    await wait(50);
    expect(s.stage.mode).toBe('card');
    expect(s.notices.entries.map(e => e.id)).toEqual(['k3:1']);
    s.stage.leave();
    await wait(6000);
    expect(card()).toBeNull();
  });
});
