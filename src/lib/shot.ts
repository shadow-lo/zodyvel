// Kontroller › Ekran görüntüsü (Aya'daki Quick Panel fikrinden ilham, kopya değil). Tam ekran: Rust bütün ekranları tek
// PNG olarak Ekran Görüntüleri klasörüne yazar, ada kendini çekimden çıkarır (controls.rs). Bölge: Windows'un kendi
// ekran alıntısı açılır. Arayüz dosyanın yolunu hiç görmez: "Aç" ve "Klasörde göster" son çekilen dosyada çalışır.
import { call, callOrThrow, inTauri } from './ipc';

/** Tam ekran görüntüsü alır; başarıda dosya adı, hatada okunur bir cümle döner. */
export async function takeShot(): Promise<{ name: string } | { error: string }> {
  if (!inTauri) return { name: 'Zodyvel önizleme.png' };
  try {
    return { name: await callOrThrow<string>('controls_screenshot') };
  } catch (e) {
    return { error: typeof e === 'string' ? e : 'Ekran görüntüsü alınamadı.' };
  }
}

/** Son görüntüyü açar ya da Gezgin'de seçili gösterir. */
export function openShot(target: 'file' | 'folder'): void {
  void call('controls_screenshot_open', { target });
}

/** Windows'un ekran alıntısı (bölge seç, Win+Shift+S ile aynı). */
export function snipRegion(): void {
  void call('controls_open', { page: 'screenclip' });
}
