// Zody'nin kural tabanlı komut ayrıştırıcısı: metni bir niyete çevirir, hiçbir şey çalıştırmaz. Kurallar dile
// bağlıdır ve komut/<dil>.ts'de durur (yalnız seçili dil yüklenir); niyeti eylem kaydına (actions.ts) götüren ve
// cevabı yazan chat.svelte.ts'dir. Anlaşılmayan cümle 'unknown' döner.

import { grammar } from './komut';
import { has } from './komut/ortak';
import type { Grammar, Intent } from './komut/tur';

export type { AskTopic, Intent, MusicOp, SettingsPage, TalkTopic, TimerOp } from './komut/tur';

/** Metni niyete çevirir. `now` tarih hesapları için (testlerde sabit). */
export const parse = (raw: string, now = new Date()): Intent => grammar.parse(raw, now);

/** Boş sohbette ve "anlamadım"da gösterilen örnekler (dokununca yazılır). */
export const EXAMPLES = grammar.examples;

/** Sohbet cümlesi bilgisayarı kullanmayı gerektiriyor gibi mi (görev kartı önerisi için). Görevi başlatmaz; yalnız öneri çıkarır. */
export function computerTaskHint(text: string, g: Grammar = grammar): boolean {
  const t = text.toLocaleLowerCase(g.id).trim();
  return t.length >= 6 && g.computer.some(re => has(t, re));
}
