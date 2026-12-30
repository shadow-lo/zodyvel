// Zody'nin dil dosyalarının (tr.ts, en.ts, …) ortak biçimi. Bir dil yalnız cümleyi buradaki niyetlerden birine
// çevirir: yeni eylem tanımlayamaz, onay veremez. Eylemi ve cevabı chat.ts seçer, eylem kaydı (actions.ts) uygular.

import type { Lang } from '../i18n';

export type MusicOp = 'pause' | 'play' | 'next' | 'prev';
export type TimerOp = 'pause' | 'start' | 'reset';
export type AskTopic = 'agents' | 'approvals' | 'today' | 'tomorrow' | 'music' | 'battery' | 'time' | 'date' | 'timer' | 'todos';
export type TalkTopic = 'hello' | 'thanks' | 'help' | 'who' | 'approve' | 'mood';
export type SettingsPage = 'wifi' | 'bluetooth' | 'sound' | 'nightlight' | 'notifications';

export type Intent =
  | { kind: 'music'; op: MusicOp }
  | { kind: 'volume'; op: 'up' | 'down' | 'mute' | 'unmute' | 'set'; level?: number }
  | { kind: 'timer'; minutes: number }
  | { kind: 'timerOp'; op: TimerOp }
  /** "durdur", "devam et": müzik mi zamanlayıcı mı, duruma bakıp sohbet katmanı seçer. */
  | { kind: 'pause' }
  | { kind: 'resume' }
  | { kind: 'focus'; on: boolean }
  | { kind: 'todo'; text: string; tag?: string }
  | { kind: 'event'; title: string; date: string; time: string | null }
  | { kind: 'dark'; on: boolean }
  | { kind: 'radio'; radio: 'wifi' | 'bluetooth'; on: boolean }
  | { kind: 'open'; target: 'taskManager' | 'settings' | 'dataFolder' }
  | { kind: 'page'; page: SettingsPage }
  | { kind: 'ask'; topic: AskTopic }
  | { kind: 'talk'; topic: TalkTopic }
  | { kind: 'unknown' };

/** Rust `jobs::small::When`: `days` bit 0 = Pazartesi … bit 6 = Pazar. */
export interface JobWhen {
  days: number;
  hour: number;
  minute: number;
}

/** İş cümlesinin kalıpları (job-match.ts). Metin `fold` ile sadeleşmiş gelir; `prefix` ham metne bakar. */
export interface JobWords {
  fork: RegExp;
  issue: RegExp;
  pull: RegExp;
  /** "incele", "özetle": fork, issue ve PR adı tek başına iş değildir. */
  review: RegExp;
  report: RegExp | null;
  /** "iş: …"; `text` grubu işin kendisi. */
  prefix: RegExp;
  /** "arka planda", "araştır". */
  cue: RegExp | null;
  /** Bütün depoları isteyen söz. */
  all: RegExp;
  /** Kayıtlı işi adıyla çağırma fiili. */
  run: RegExp;
}

export interface Grammar {
  id: Lang;
  /** Boş sohbette ve "anlamadım"da gösterilen örnekler (dokununca yazılır): her biri bu dosyayla anlaşılmalı. */
  examples: string[];
  parse(raw: string, now: Date): Intent;
  job: JobWords;
  /** "her pazartesi 9'da"; olmayan dilde iş sözle zamanlanmaz (Ayarlar'dan yapılır). */
  when?(text: string): JobWhen | null;
  /** "bunu her pazartesi yap": son iş kartını kaydetme isteği. */
  save?(raw: string): { when: JobWhen | null; name: string | null } | null;
  /** Bilgisayarı kullanmayı gerektiriyor gibi duran cümleler (yalnız öneri kartı). */
  computer: RegExp[];
  /** Uzun cevap isteyen sözler: asistan modelini seçer. */
  long: RegExp;
}
