// Windows bildirimleri Ada'da (Rust: src-tauri/src/win_notes.rs). Rust yalnız kullanıcının seçtiği uygulamalardan ve
// yalnız özellik açıkken olay yollar; metinler bellekte sıra bitene kadar durur, kayda ya da diske yazılmaz.
import { call, inTauri, on } from './ipc';
import type { MsgApp } from './types';

export interface WinNote {
  id: number;
  app: string;
  aumid: string;
  title: string;
  body: string;
  /** Mesaj kartı (Ayarlar › Özellikler › Mesajlar); yoksa sıradan Windows bildirimi. */
  msg?: MsgApp | null;
  /** Mesaj kartı: yazan kişinin fotoğrafı (data: adresi). */
  photo?: string | null;
}

export function watchWinNotes(show: (n: WinNote) => void): () => void {
  return on<WinNote>('winnotes://new', show);
}

/** Bildirimin uygulamasını açar (kimlikten Rust bulur; arayüz adres vermez). */
export function openWinNote(id: number): Promise<void> {
  return call('notifs_open', { id });
}

/** Mesaj kartı: yalnız uygulamayı öne getirir. */
export function openMessages(app: MsgApp): Promise<void> {
  return call('messages_open', { app });
}

const icons = $state<Record<string, string | null>>({});
const asked = new Set<string>();

/** Uygulamanın simgesi; ilk soruşta istenir, gelene kadar (ya da yoksa) null: Zody çizilir. */
export function winIcon(aumid: string): string | null {
  if (inTauri && aumid && !asked.has(aumid)) {
    asked.add(aumid);
    void call<string | null>('notifs_icon', { aumid }).then(url => {
      if (url) icons[aumid] = url;
    });
  }
  return icons[aumid] ?? null;
}
