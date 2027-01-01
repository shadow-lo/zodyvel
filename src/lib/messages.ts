// Mesaj kartları (Discord, WhatsApp): Rust'ın süzdüğü bildirimden sıraya girecek kart. Saf. Yazılar dış içeriktir: düz
// yazı çizilir, yalnız sırası bitene kadar bellekte durur.
import type { Toast } from './notice';
import type { Entry, Incoming } from './notice-queue';
import type { MessagePrefs, MsgApp } from './types';
import type { WinNote } from './win-notes.svelte';

/** Aynı kişiden (ya da sohbetten) gelenler tek kartta toplanır: yazı en yenisinin, öncekilerin sayısı "+2 mesaj daha".
 *  Kartı kapandıktan sonra gelen, yeni kart açar. */
export function messageEntry(list: readonly Entry[], n: WinNote, app: MsgApp): Incoming {
  const key = `msg:${app}:${n.title.toLowerCase()}`;
  const last = list.find(e => e.id === key);
  const toast: Toast = { key, mood: 'idle', title: n.title || n.app, detail: n.body || 'Yeni mesaj', tab: 'pc', win: { id: n.id, app: n.app, aumid: n.aumid, msg: app, photo: n.photo ?? null } };
  return { id: key, src: { type: 'toast', toast }, group: `msg:${app}`, folded: last ? last.folded + 1 : 0 };
}

/** Bekleyen kart ayara hâlâ uyuyor mu. "Metni gizle" açılınca metni taşıyanlar da düşer. */
export function allowed(toast: Toast, prefs: MessagePrefs | undefined): boolean {
  const app = toast.win?.msg;
  return Boolean(app && prefs?.on && prefs[app] && (!prefs.hideText || toast.detail === 'Yeni mesaj'));
}
