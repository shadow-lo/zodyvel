// Z8: Zody'den küçük, motive edici dürtmeler. Yalnız yerel veriden (bugün biten işler); en çok `everyMin`'de
// bir, 23:00–09:00 arası hiç. Tam ekran/sunum/rahatsız etme denetimi çağıranda (Rust `system_quiet`).
// Saf fonksiyon: zamanlayıcı yok, bir iş bitince bir kez sorulur.
import type { Toast } from './notice';
import { pick } from './tone';

export const QUIET_FROM = 23;
export const QUIET_TO = 9;
/** Dürtme gönderilen gün içi iş sayıları (her biri en çok bir kez). */
const MILESTONES = [1, 3, 5, 10, 15, 20] as const;

const LINES: Record<number, readonly string[]> = {
  1: ['Günün ilk işi bitti, güzel başlangıç ☀️', 'İlk iş tamam, ısındık 🔥'],
  3: ['Bugün 3 iş bitti, akıştasın ✨', '3 iş tamam, iyi gidiyoruz 👏'],
  5: ['5 iş bitti! Bir bardak su iyi gelir 💧', 'Bugün 5. iş, harika tempo 🚀'],
  10: ['10 iş! Kısa bir mola hak ettin ☕', 'Bugün 10 işi bitirdik, helal olsun 🙌'],
  15: ['15 iş bitti, gözlerini bir dinlendir 🌿', '15 iş! Bugün çok verimlisin ✨'],
  20: ['20 iş! Bugünlük yeter mi ne dersin? 🌙', 'Bugün 20 iş bitti, inanılmaz 🏆'],
};

export function quietHour(now: Date): boolean {
  const h = now.getHours();
  return h >= QUIET_FROM || h < QUIET_TO;
}

export interface NudgeInput {
  /** Bugün biten iş (tur) sayısı, az önce biten dahil. */
  doneToday: number;
  now: Date;
  /** Son dürtmenin anı (ms); hiç yoksa null. */
  lastAt: number | null;
  everyMin: number;
}

/** Gösterilecek dürtme; yoksa null. */
export function nudgeFor({ doneToday, now, lastAt, everyMin }: NudgeInput): Toast | null {
  if (!(MILESTONES as readonly number[]).includes(doneToday) || quietHour(now)) return null;
  if (lastAt !== null && now.getTime() - lastAt < Math.max(60, everyMin) * 60_000) return null;
  const day = `${now.getFullYear()}-${now.getMonth() + 1}-${now.getDate()}`;
  const key = `nudge:${day}:${doneToday}`;
  return { key, mood: 'done', title: pick(key, LINES[doneToday] ?? []), detail: 'Bugün', tab: 'ai' };
}
