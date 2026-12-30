// Arama sonucunu açar (arama çubuğu ve Sade'nin Ara ekranı). Hata olursa atar; metni Rust verir.
import { callOrThrow } from './ipc';
import type { QuickItem } from './quick';

/** Ayarlar penceresinin son sayfa anahtarı (settings/state.svelte.ts); yeni pencere bu sayfayla açılır. */
const PAGE_KEY = 'zodyvel.settings.page';

export async function runQuick(it: QuickItem): Promise<void> {
  if (it.kind === 'app') await callOrThrow('launcher_open', { id: it.id });
  else if (it.kind === 'shortcut') await callOrThrow('apps_launch', { id: it.id });
  else if (it.kind === 'winset') await callOrThrow('launcher_setting_open', { id: it.id });
  else if (it.kind === 'url') await callOrThrow('launcher_url', { url: it.id });
  else if (it.kind === 'web') await callOrThrow('launcher_web', { query: it.id });
  else if (it.kind === 'setting') {
    try {
      localStorage.setItem(PAGE_KEY, it.id);
    } catch {
      // Depolama kapalıysa pencere son sayfasıyla açılır.
    }
    await callOrThrow('open_settings', { page: it.id });
  }
}
