// Su modülü, "saatli bardak": hedef su saatlerine (`from`–`to`) eşit yayılır; Zody yalnız geride kalınca hatırlatır.
// Hedef dolunca, su saatleri dışında, tam ekranda ve rahatsız etmede hiç gelmez (son ikisi çağıranda, `system_quiet`).
// Saf fonksiyonlar: zamanlayıcı yok; çağıran dakikalık sayaçla (data.minute) bakar, modül kapalıyken hiç bakmaz.
// Bardak sayısı Rust water.rs'te (DPAPI).
import type { Toast } from './notice';
import { pick } from './tone';

/** Hatırlatma çentikte bu kadar kalır (Bitiş kartı gibi büyük); dokunulmazsa kendiliğinden kalkar. */
export const WATER_SHOW_MS = 60_000;
/** "İçtim"den sonra dolan bardak ve "Geri al" bu kadar görünür, sonra kart kapanır. */
export const WATER_DONE_MS = 3200;
/** Bir dürtmeden (nudge.ts) sonra en az bu kadar su notu gelmez: iki not üst üste binmesin. */
export const AFTER_NUDGE_MS = 15 * 60_000;
/** "15 dk sonra" düğmesi. */
export const WATER_LATER_MS = 15 * 60_000;
/** Ertelenen hatırlatma bundan eskiyse unutulur (bilgisayar kapalı kalmış olabilir). */
const LATER_OLD_MS = 2 * 3_600_000;

export interface WaterTime {
  now: Date;
  /** Son su notunun ya da son içilen bardağın anı (ms), hangisi yeniyse; hiç yoksa null. */
  lastAt: number | null;
  /** Modülün açıldığı/uygulamanın başladığı an (ilk not hemen gelmesin). */
  since: number;
  /** Son dürtmenin anı (nudge.ts); yoksa null. */
  nudgeAt: number | null;
  /** "15 dk sonra" denince yeniden sorulacak an; yoksa null. */
  laterAt: number | null;
  /** İki hatırlatma arasında en az bu kadar dakika. */
  everyMin: number;
  /** Su saatleri (saat, 0–24). */
  from: number;
  to: number;
}

/** Yerel gün anahtarı ("YYYY-MM-DD"); Rust water.rs aynı biçimi bekler. */
export function dayKey(now: Date): string {
  const p = (n: number) => String(n).padStart(2, '0');
  return `${now.getFullYear()}-${p(now.getMonth() + 1)}-${p(now.getDate())}`;
}

const hour = (now: Date) => now.getHours() + now.getMinutes() / 60;

/** Şu ana kadar içilmiş olması iyi olan pay (0..1): bardaktaki çizginin yüksekliği. */
export function waterPace(now: Date, from: number, to: number): number {
  return Math.min(1, Math.max(0, (hour(now) - from) / Math.max(1, to - from)));
}

/** Kaç tam bardak geride (0: zamanında). */
export function waterBehind(now: Date, glasses: number, goal: number, from: number, to: number): number {
  return Math.max(0, Math.floor(waterPace(now, from, to) * goal - glasses + 1e-6));
}

/** Hatırlatma saati uygun mu. Geride olup olmadığına çağıran ayrıca bakar (`waterBehind`). */
export function waterDue({ now, lastAt, since, nudgeAt, laterAt, everyMin, from, to }: WaterTime): boolean {
  const h = hour(now);
  if (h < from || h >= to) return false;
  const t = now.getTime();
  if (nudgeAt !== null && t - nudgeAt < AFTER_NUDGE_MS) return false;
  if (laterAt !== null && t - laterAt < LATER_OLD_MS) return t >= laterAt;
  return t - Math.max(lastAt ?? 0, since) >= Math.max(60, everyMin) * 60_000;
}

/** Kartlardaki kısa durum. */
export function waterWord(now: Date, glasses: number, goal: number, from: number, to: number): string {
  if (glasses >= goal) return 'Bugünlük tamam';
  if (hour(now) >= to) return `${goal - glasses} bardak eksik`;
  const behind = waterBehind(now, glasses, goal, from, to);
  return behind ? `${behind} bardak geridesin` : 'Tam zamanındasın';
}

/** Durumun altındaki açıklama: gerideyken bu saatte kaç bardak iyi olurdu, değilse kaç bardak kaldı. */
export function waterHint(now: Date, glasses: number, goal: number, from: number, to: number): string {
  if (glasses >= goal) return 'Hedefe ulaştın';
  const behind = hour(now) < to ? waterBehind(now, glasses, goal, from, to) : 0;
  const clock = `${String(now.getHours()).padStart(2, '0')}:${String(now.getMinutes()).padStart(2, '0')}`;
  return behind ? `${clock} için ${glasses + behind} bardak iyi olurdu` : `${goal - glasses} bardak kaldı`;
}

/** Gösterilecek hatırlatma. */
export function waterToast(now: Date, glasses: number, goal: number, from: number, to: number): Toast {
  const behind = waterBehind(now, glasses, goal, from, to);
  return {
    key: `water:${now.getTime()}`,
    mood: 'idle',
    title: behind ? `${behind} bardak geridesin` : 'Bir bardak su?',
    detail: behind ? waterHint(now, glasses, goal, from, to) : waterDetail(glasses, goal),
    tab: 'today',
    finish: { kind: 'water', glasses, goal, drank: false, pace: waterPace(now, from, to) },
  };
}

/** "Bugün 3 / 8 bardak" ya da hedef dolunca "Bugünkü hedef tamam". */
export function waterDetail(glasses: number, goal: number): string {
  return glasses >= goal ? `Bugün ${glasses} bardak · hedef tamam ✨` : `Bugün ${glasses} / ${goal} bardak`;
}

/** "İçtim"den sonraki kısa teşekkür. */
export function drankLine(glasses: number, goal: number): string {
  if (glasses === goal) return 'Günlük hedef tamam! 🎉';
  if (glasses > goal) return 'Bugün çok iyisin 💧';
  return pick(`drank:${glasses}`, ['Afiyet olsun 💧', 'Harika, bir bardak daha 💧', 'Güzel, devam 💧']);
}

/** Bardağın kenarındaki saat ölçeği: su saatlerine yayılan en çok `most` tam saat ve yükseklikleri (0..1). */
export function waterScale(from: number, to: number, most = 6): { hour: number; at: number }[] {
  const span = Math.max(1, to - from);
  const step = Math.max(1, Math.ceil(span / most));
  const out: { hour: number; at: number }[] = [];
  for (let h = from + Math.ceil(step / 2); h < to; h += step) out.push({ hour: h, at: (h - from) / span });
  return out;
}

const DAY_LETTERS = ['Paz', 'Pzt', 'Sal', 'Çar', 'Per', 'Cum', 'Cmt'] as const;

/** Son yedi günün adları, sonuncusu bugün (`weekDays` ile aynı sıra). */
export function weekNames(now: Date): string[] {
  return Array.from({ length: 7 }, (_, i) => DAY_LETTERS[(now.getDay() + i + 1) % 7]!);
}

/** Son yedi günün anahtarları, sonuncusu bugün (gün ortasından sayılır: yaz saati geçişi günü kaydırmaz). */
export function weekDays(now: Date): string[] {
  return Array.from({ length: 7 }, (_, i) => dayKey(new Date(now.getFullYear(), now.getMonth(), now.getDate() - 6 + i, 12)));
}
