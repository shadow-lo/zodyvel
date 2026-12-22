// Sabah notu (Faz 5 F4, Özellikler › Sabah notu): Gün sekmesinin en üstünde tek kart. Yapay zekâ yok, metin
// şablondan kurulur; verisi olmayan satır çıkmaz. Yalnız 06:00–11:00 arasında görünür; o gün bir kez
// kapatılınca geri gelmez. Dünkü biten AI görevleri yerel sayaçtan (bu pencerenin deposu) okunur.

import { hm, isoDay, minuteOf, plansOn } from './agenda';
import type { Battery, CalEvent, Todo } from './types';

export const MORNING_FROM = 6;
export const MORNING_TO = 11;

/** Sabah penceresi: [06:00, 11:00). */
export function isMorning(now: Date): boolean {
  const h = now.getHours();
  return h >= MORNING_FROM && h < MORNING_TO;
}

export interface MorningInput {
  now: Date;
  /** Ajanda modülü kapalıysa null (satır çıkmaz). */
  events: CalEvent[] | null;
  todos: Todo[] | null;
  /** Mail kaynağı kapalıysa ya da bağlı değilse null. */
  unread: number | null;
  /** Yalnız pili olan bilgisayarda dolu. */
  battery: Battery | null;
  /** Dün biten AI görevi sayısı; bilinmiyorsa null. */
  doneYesterday: number | null;
}

export interface MorningLine {
  key: 'first' | 'todos' | 'mail' | 'battery' | 'yesterday';
  label: string;
  value: string;
}

export interface MorningNote {
  headline: string;
  lines: MorningLine[];
}

export function morningNote(i: MorningInput): MorningNote {
  const today = isoDay(i.now);
  const nowMin = i.now.getHours() * 60 + i.now.getMinutes();
  const plans = i.events ? plansOn(i.events, today) : [];
  // Sıradaki iş: saati geçmemiş ilk saatli plan; yoksa gün boyu planlardan ilki.
  const timed = plans.filter(e => e.time !== null);
  const next = timed.find(e => (minuteOf(e.time) ?? 0) + (e.minutes ?? 0) > nowMin) ?? null;
  const first = next ?? plans.find(e => e.time === null) ?? null;

  let headline = 'Günaydın.';
  if (plans.length) {
    const at = next?.time ? `, ilki ${hm(minuteOf(next.time) ?? 0)}` : '';
    headline = `Günaydın. Bugün ${plans.length} işin var${at}.`;
  }

  const lines: MorningLine[] = [];
  if (first) lines.push({ key: 'first', label: 'İlk iş', value: first.time ? `${hm(minuteOf(first.time) ?? 0)} · ${first.title}` : `Gün boyu · ${first.title}` });
  const open = i.todos?.filter(t => !t.done).length ?? 0;
  if (open) lines.push({ key: 'todos', label: 'Görevler', value: `${open} açık` });
  if (i.unread) lines.push({ key: 'mail', label: 'Posta', value: `${i.unread} okunmamış` });
  if (i.battery) lines.push({ key: 'battery', label: 'Pil', value: `%${Math.round(i.battery.percent)}${i.battery.plugged ? ' · şarjda' : ''}` });
  if (i.doneYesterday) lines.push({ key: 'yesterday', label: 'Dün', value: `${i.doneYesterday} AI görevi bitti` });
  return { headline, lines };
}

// --- Yerel sayaçlar (localStorage). Depo yoksa sessizce çalışmaz. ---

const DONE_KEY = 'zodyvel.doneDays';
const CLOSED_KEY = 'zodyvel.morningClosed';

type DoneDays = Record<string, number>;

/** Sayaçta yalnız bugün ve dün tutulur. */
export function bumpDone(days: DoneDays, now: Date): DoneDays {
  const today = isoDay(now);
  const yesterday = isoDay(new Date(now.getFullYear(), now.getMonth(), now.getDate() - 1));
  const next: DoneDays = {};
  if (days[yesterday]) next[yesterday] = days[yesterday];
  next[today] = (days[today] ?? 0) + 1;
  return next;
}

export function yesterdayCount(days: DoneDays, now: Date): number {
  return days[isoDay(new Date(now.getFullYear(), now.getMonth(), now.getDate() - 1))] ?? 0;
}

function read<T>(key: string, fallback: T): T {
  try {
    const raw = localStorage.getItem(key);
    return raw ? (JSON.parse(raw) as T) : fallback;
  } catch {
    return fallback;
  }
}

function write(key: string, value: unknown): void {
  try {
    localStorage.setItem(key, JSON.stringify(value));
  } catch {
    // Depo yok ya da dolu: sayaç tutulmaz.
  }
}

export function recordDone(now = new Date()): void {
  write(DONE_KEY, bumpDone(read<DoneDays>(DONE_KEY, {}), now));
}

/** Bugün biten AI turları (G6, Gün › Bugün özeti). */
export function doneToday(now = new Date()): number {
  return read<DoneDays>(DONE_KEY, {})[isoDay(now)] ?? 0;
}

export function doneYesterday(now = new Date()): number {
  return yesterdayCount(read<DoneDays>(DONE_KEY, {}), now);
}

export function morningClosed(now = new Date()): boolean {
  return read<string>(CLOSED_KEY, '') === isoDay(now);
}

export function closeMorning(now = new Date()): void {
  write(CLOSED_KEY, isoDay(now));
}
