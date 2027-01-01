// Ayarlar sayfaları: menü, geri düğmesi ve arama aynı listeden beslenir. Satırlar rows.ts'te, her sayfa pages/<Ad>.svelte.
// Bu dosyayı ada penceresi de (arama) içe aktarır: yalnız veri ve saf fonksiyon, pencere durumu yok.

import type { IconName } from './Icon.svelte';

export type Page =
  | 'ekran' | 'profil' | 'ada' | 'sekmeler' | 'centik' | 'widget' | 'dock' | 'baslat' | 'cember'
  | 'gorunum' | 'ai' | 'limit' | 'zody' | 'isler' | 'mesaj' | 'mail' | 'github' | 'gunluk' | 'pc' | 'bildirim' | 'kisayol' | 'sistem';

export interface PageDef {
  id: Page;
  name: string;
  icon: IconName;
  /** Başlığın altındaki tek cümle. */
  lead: string;
  /** Üst sayfa: menüde görünmez, başında geri düğmesi olur. */
  parent?: Page;
  /** Sayfadaki görünüm ayarları açık profile kaydedilir (src-tauri/src/profiles.rs `SETTINGS`, `DOCK`). */
  look?: true;
}

/** Sıra menü ve arama sırasıdır. Kimlikler yalnız küçük ASCII harf (Rust `open_settings` süzer). */
export const PAGES: readonly PageDef[] = [
  { id: 'ekran', name: 'Ekranım', icon: 'pc', lead: 'Değiştirmek istediğin yere tıkla.' },
  { id: 'ada', look: true, parent: 'ekran', name: 'Ada', icon: 'island', lead: 'Ekranın üst ortasında duran parça.' },
  { id: 'sekmeler', look: true, parent: 'ada', name: 'Sekmeler ve sırası', icon: 'grid', lead: "Adada neler görünsün, hangi sırayla. Widget'ların kendi sayfası var." },
  { id: 'centik', look: true, parent: 'ekran', name: 'Yan çentik', icon: 'notch', lead: 'Ekranın kenarındaki ince çizgi. Üzerine gidince açılır.' },
  { id: 'widget', look: true, parent: 'ekran', name: "Widget'lar", icon: 'grid', lead: 'Masaüstünde duran küçük kartlar.' },
  { id: 'dock', look: true, parent: 'ekran', name: 'Dock', icon: 'dock', lead: 'Görev çubuğunun yerine Zodyvel çubuğu. Deneme sürümünde.' },
  { id: 'baslat', look: true, parent: 'ekran', name: 'Başlat menüsü', icon: 'start', lead: 'Windows tuşuyla açılan menü.' },
  { id: 'cember', look: true, parent: 'ekran', name: 'Çember menü', icon: 'ring', lead: 'İmlecin çevresinde açılan menü.' },
  { id: 'profil', name: 'Profiller', icon: 'profiles', lead: 'Ekranının farklı hâlleri. Tıkla, hemen geç.' },
  { id: 'gorunum', look: true, name: 'Görünüm', icon: 'palette', lead: 'Renkler, tema ve dil.' },
  { id: 'ai', name: 'Yapay zekâ', icon: 'ai', lead: 'Claude, Codex ve Zody.' },
  { id: 'limit', parent: 'ai', name: 'Limit ve kullanım', icon: 'chart', lead: 'Claude hakkın ve harcaman.' },
  { id: 'zody', parent: 'ai', name: 'Zody asistanı', icon: 'spark', lead: "Zody'ye ne kadar izin verdiğin burada." },
  { id: 'isler', parent: 'ai', name: "Zody'nin işleri", icon: 'plan', lead: 'İşi yaz, Zody arka planda yapsın.' },
  { id: 'mesaj', name: 'Mesaj ve mail', icon: 'mail', lead: 'Discord, WhatsApp, mail ve diğer uygulamalar.' },
  { id: 'mail', parent: 'mesaj', name: 'Mail', icon: 'mail', lead: 'Gmail hesapların.' },
  { id: 'github', parent: 'mesaj', name: 'GitHub', icon: 'branch', lead: 'Depoların ve hesabın.' },
  { id: 'gunluk', name: 'Günlük', icon: 'today', lead: 'Müzik, yapılacaklar, su ve hava.' },
  { id: 'pc', name: 'Bilgisayar', icon: 'chart', lead: 'İşlemci, pil, dosyalar ve arama.' },
  { id: 'bildirim', name: 'Bildirim ve ses', icon: 'bell', lead: 'Zody ne zaman haber versin, ne zaman sussun.' },
  { id: 'kisayol', name: 'Kısayollar', icon: 'key', lead: 'Değiştirmek için tuşa bas.' },
  { id: 'sistem', name: 'Zodyvel', icon: 'info', lead: 'Başlangıç, güncelleme ve yardım.' },
];

/** Eski sayfa kimlikleri: saklanmış son sayfa, eski bağlantılar ve adadan gelen istekler. */
const OLD: Record<string, Page> = {
  genel: 'ekran',
  moduller: 'sekmeler',
  kaynaklar: 'mesaj',
  ozellikler: 'ekran',
  baglanti: 'ai',
  baslangic: 'sistem',
  hakkinda: 'sistem',
};

export const pageOf = (id: Page): PageDef => PAGES.find(p => p.id === id)!;

/** Verilen kimliğin bugünkü sayfası; tanınmıyorsa null. */
export function resolvePage(id: string | null | undefined): Page | null {
  if (!id) return null;
  return PAGES.find(p => p.id === id)?.id ?? (Object.hasOwn(OLD, id) ? OLD[id]! : null);
}

/** Sayfanın menüdeki üst sayfası. */
export function topOf(id: Page): Page {
  const up = pageOf(id).parent;
  return up ? topOf(up) : id;
}

/** Aramada "nerede" yazısı: "Yapay zekâ › Limit ve kullanım". Ekranım'ın parçaları yalnız kendi adıyla. */
export function pathOf(id: Page): string {
  const p = pageOf(id);
  return p.parent && p.parent !== 'ekran' ? `${pageOf(p.parent).name} › ${p.name}` : p.name;
}
