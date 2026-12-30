// Ayarlar (Denetim Merkezi) sayfaları: menü ve arama dizini aynı listeden beslenir. Yeni sayfa eklerken dosya adını `SOURCES`
// eşlemesine de yaz (tests/search.test.ts eksik olanı yakalar).

import { t } from '../lib/i18n';
import type { IconName } from './Icon.svelte';
import type { Page } from './state.svelte';

/** Alt bölümler: arama, "ayara git" ve eski bağlantılar (settings://goto) bu kimliklerle çalışır.
 *  Sıra GROUPS ile aynı (tests/search.test.ts denetler). */
export const PAGES: { id: Page; name: string; icon: IconName }[] = [
  { id: 'genel', name: 'Genel bakış', icon: 'home' },
  { id: 'gorunum', name: 'Görünüm', icon: 'palette' },
  { id: 'ada', name: 'Ada', icon: 'island' },
  { id: 'moduller', name: 'Modüller', icon: 'grid' },
  { id: 'kaynaklar', name: 'Kaynaklar', icon: 'grid' },
  { id: 'ozellikler', name: 'Özellikler', icon: 'spark' },
  { id: 'widget', name: "Widget'lar", icon: 'grid' },
  { id: 'dock', name: 'Dock', icon: 'pc' },
  { id: 'baslat', name: 'Başlat menüsü', icon: 'grid' },
  { id: 'cember', name: 'Çember menü', icon: 'ring' },
  { id: 'zody', name: 'Zody asistanı', icon: 'ai' },
  { id: 'isler', name: "Zody'nin işleri", icon: 'plan' },
  { id: 'bildirim', name: 'Bildirimler', icon: 'bell' },
  { id: 'baglanti', name: 'Bağlantılar', icon: 'link' },
  { id: 'kisayol', name: 'Kısayollar', icon: 'key' },
  { id: 'baslangic', name: 'Başlangıç', icon: 'power' },
  { id: 'hakkinda', name: 'Hakkında', icon: 'info' },
];

export type Top = 'genel' | 'gorunum' | 'moduller' | 'widget' | 'cember' | 'zody' | 'bildirim' | 'sistem';
/** Özellikler sayfasının parçaları: her parça ilgili üst sayfada çizilir (Features.svelte `part`). */
export type FeaturePart = 'ada' | 'uyari' | 'claude' | 'diger';

/** Denetim Merkezi (2026-12-18): 14 sayfa yerine menüde 8 üst sayfa ("Widget ve Dock" 19.12'de, "Çember menü" 28.12'de ayrıldı). Her üst sayfa alt bölümlerini alt alta
 *  çizer; `pages` her alt sayfayı bir kez, menü sırasıyla içerir. */
export const GROUPS: { id: Top; title: string; note: string; icon: IconName; pages: Page[] }[] = [
  { id: 'genel', title: 'Genel', note: '', icon: 'home', pages: ['genel'] },
  { id: 'gorunum', title: 'Görünüm', note: 'Adanın nasıl göründüğü ve nasıl davrandığı.', icon: 'palette', pages: ['gorunum', 'ada'] },
  { id: 'moduller', title: 'Modüller', note: 'Adada ne görünsün? Kapalı modül hiçbir veri okumaz.', icon: 'grid', pages: ['moduller', 'kaynaklar', 'ozellikler'] },
  { id: 'widget', title: 'Widget ve Dock', note: "Masaüstünde ya da kenardaki çentikte duran widget'lar, ekranın altındaki Dock ve Windows tuşuyla açılan Başlat menüsü.", icon: 'pc', pages: ['widget', 'dock', 'baslat'] },
  { id: 'cember', title: 'Çember menü', note: '', icon: 'ring', pages: ['cember'] },
  { id: 'zody', title: 'Zody ve AI', note: 'Zody asistanı, işleri ve AI oturumlarının davranışı.', icon: 'ai', pages: ['zody', 'isler'] },
  { id: 'bildirim', title: 'Bildirimler', note: '', icon: 'bell', pages: ['bildirim'] },
  { id: 'sistem', title: 'Sistem', note: 'Bağlantılar, kısayollar, başlangıç ve sürüm.', icon: 'power', pages: ['baglanti', 'kisayol', 'baslangic', 'hakkinda'] },
];

/** Üst sayfada çizilecek bölümler, sırasıyla. Özellikler parçaları konularının yanına yerleşir. */
export const BLOCKS: Record<Top, { page: Page; part?: FeaturePart }[]> = {
  genel: [{ page: 'genel' }],
  gorunum: [{ page: 'gorunum' }, { page: 'ada' }, { page: 'ozellikler', part: 'ada' }],
  moduller: [{ page: 'moduller' }, { page: 'kaynaklar' }, { page: 'ozellikler', part: 'diger' }],
  widget: [{ page: 'widget' }, { page: 'dock' }, { page: 'baslat' }],
  cember: [{ page: 'cember' }],
  zody: [{ page: 'zody' }, { page: 'ozellikler', part: 'claude' }, { page: 'isler' }],
  bildirim: [{ page: 'bildirim' }, { page: 'ozellikler', part: 'uyari' }],
  sistem: [{ page: 'baglanti' }, { page: 'kisayol' }, { page: 'baslangic' }, { page: 'hakkinda' }],
};

/** Özellikler satırlarının grubu → aramada gidilecek alt sayfa (parçanın çizildiği üst sayfada). */
export const FEATURE_GROUP_PAGE: Record<string, Page> = { [t('Ada')]: 'ada', [t('AI uyarıları')]: 'bildirim', Claude: 'zody' };

/** Alt sayfanın bulunduğu üst sayfa. */
export function topOf(page: Page): Top {
  return GROUPS.find(g => g.pages.includes(page))?.id ?? 'genel';
}

/** Sayfa kimliği → pages/ klasöründeki dosya. */
export const SOURCES: Record<Page, string> = {
  genel: 'Overview',
  gorunum: 'Appearance',
  ada: 'IslandPage',
  moduller: 'Modules',
  ozellikler: 'Features',
  kaynaklar: 'Sources',
  zody: 'ZodyAssistant',
  isler: 'Jobs',
  bildirim: 'Notifications',
  baglanti: 'Connections',
  kisayol: 'Shortcuts',
  widget: 'Widgets',
  dock: 'Dock',
  baslat: 'StartMenu',
  cember: 'RingMenu',
  baslangic: 'Startup',
  hakkinda: 'About',
};
