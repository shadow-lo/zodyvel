// Süren aramaların canlı hâli ve düğmeleri. Ayar kapalıyken Rust olay göndermez, liste boştur, hiçbir şey çalışmaz.
import type { Call, CallApp, CallError, CallOp, Incoming } from './calls';
import { call, callOrThrow, on } from './ipc';

/** Basıştan sonra yeni durum bu sürede gelmezse düğme yine açılır. */
const LOCK_MS = 700;
/** Hatadan sonra gerçek durum bu süre sonunda yeniden sorulur; o zamana dek "bilinmiyor" yazar. */
const ASK_MS = 1200;
/** Hata yazısı bu kadar durur. */
const ERROR_MS = 4000;

let raw = $state.raw<readonly Call[]>([]);
let ringing = $state.raw<readonly Incoming[]>([]);
/** Basış sürüyor: aynı uygulamanın düğmeleri kilitli. */
let busy = $state.raw<readonly CallApp[]>([]);
/** Son basış olmadı: durumuna güvenilmez. */
let doubt = $state.raw<readonly CallApp[]>([]);
let errors = $state.raw<Partial<Record<CallApp, CallError>>>({});
const live = $derived<readonly Call[]>(doubt.length ? raw.map(c => (doubt.includes(c.app) ? { ...c, mic: null, deaf: null, sure: false } : c)) : raw);
/** İlk aramanın göründüğü an: yan hap yalnız o zaman belirerek gelir. */
let litAt = 0;
const timers = new Set<ReturnType<typeof setTimeout>>();

export const liveCalls = (): readonly Call[] => live;
export const ringingCalls = (): readonly Incoming[] => ringing;
export const showRinging = (next: readonly Incoming[]) => void (ringing = next);
export const callBusy = (app: CallApp): boolean => busy.includes(app);
export const callFault = (app: CallApp): CallError | null => errors[app] ?? null;
export const callsLitAt = (): number => litAt;

const later = (ms: number, run: () => void) => {
  const id = setTimeout(() => (timers.delete(id), run()), ms);
  timers.add(id);
};
const drop = (list: readonly CallApp[], app: CallApp) => list.filter(a => a !== app);

export function showCalls(next: readonly Call[]) {
  if (!raw.length && next.length) litAt = Date.now();
  // Durumu değişen uygulamanın kilidi ve kuşkusu biter.
  for (const c of raw) {
    if (JSON.stringify(c) === JSON.stringify(next.find(n => n.app === c.app))) continue;
    busy = drop(busy, c.app);
    doubt = drop(doubt, c.app);
  }
  raw = next;
}

export function watchCalls(): () => void {
  let told = false;
  const stop = on<Call[]>('calls://changed', next => {
    told = true;
    showCalls(next);
  });
  let rang = false;
  const quiet = on<Incoming[]>('calls://ringing', next => {
    rang = true;
    showRinging(next);
  });
  // Sorulurken olay gelirse olay geçerlidir.
  void call<Call[]>('calls_now').then(next => {
    if (!told && next) showCalls(next);
  });
  void call<Incoming[]>('calls_ringing').then(next => {
    if (!rang && next) showRinging(next);
  });
  return () => {
    stop();
    quiet();
    timers.forEach(clearTimeout);
    timers.clear();
    raw = [];
    ringing = [];
    busy = doubt = [];
    errors = {};
  };
}

/** Bir kez basar. Yeni durum `calls://changed` ile gelir; olmadıysa sebebi `callFault` söyler. */
export async function pressCall(app: CallApp, op: CallOp): Promise<void> {
  if (busy.includes(app)) return;
  busy = [...busy, app];
  if (errors[app]) errors = { ...errors, [app]: undefined };
  try {
    await callOrThrow('calls_action', { app, op });
    later(op === 'open' ? 0 : LOCK_MS, () => (busy = drop(busy, app)));
  } catch (e) {
    const error: CallError = e === 'gone' || e === 'unsure' || e === 'late' ? e : 'failed';
    busy = drop(busy, app);
    errors = { ...errors, [app]: error };
    later(ERROR_MS, () => {
      if (errors[app] === error) errors = { ...errors, [app]: undefined };
    });
    if (op === 'open' || op === 'accept' || op === 'reject') return;
    doubt = [...drop(doubt, app), app];
    later(ASK_MS, () =>
      void call<Call[]>('calls_now').then(next => {
        if (next) showCalls(next);
        doubt = drop(doubt, app);
      }),
    );
  }
}

const icons = new Map<CallApp, Promise<string | null>>();
/** Uygulamanın simgesi; bir kez sorulur. */
export function callIcon(app: CallApp): Promise<string | null> {
  let icon = icons.get(app);
  if (!icon) icons.set(app, (icon = call<string | null>('calls_icon', { app }).then(url => url ?? null)));
  return icon;
}
