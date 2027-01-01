// Discord ve WhatsApp seçimleri (aramalar ve mesajlar). Kayıttaki ana anahtar (`on`) ekranda yok; seçimlerden çıkar.

import type { CallPrefs, MsgApp } from '../lib/types';

export type Channels = CallPrefs;

/** Ekranda görünen seçim: ana anahtar kapalıysa ikisi de kapalı. */
export function shownChannels(p: Channels): Record<MsgApp, boolean> {
  return { discord: p.on && p.discord, whatsapp: p.on && p.whatsapp };
}

/** Bir seçim değişince yazılacak kayıt. Öteki seçim ekranda göründüğü hâliyle yazılır: kapalı ana anahtarın ardındaki
 *  eski `true` kullanıcı istemeden açılmasın. */
export function setChannel<T extends Channels>(p: T, app: MsgApp, on: boolean): T {
  const next = { ...shownChannels(p), [app]: on };
  return { ...p, ...next, on: next.discord || next.whatsapp };
}
