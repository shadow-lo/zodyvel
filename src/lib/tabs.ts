// Sekme kaydı (Faz 2b): adanın bütün sekmeleri tek yerde. `Tab` tipi, simge çubuğunun sırası, ipuçları,
// boylar ve seviye kuralı (island-machine) buradan okunur. Yeni bir sekme buraya bir satır ve
// `src/island/tab-views.ts`'e bir yükleyici ekleyerek doğar (ikincisi `satisfies Record<Tab, …>` ile
// zorunlu: eksik kalırsa derleme durur).
//
// K11 (9 Kasım): mini → ayrıntı iki aşaması yalnız AI Yöneticisi'nde kalır. Diğer sekmeler
// tek, sabit ekrandır (`fixed`): sekmeye girince doğrudan tam ekran açılır, basınca büyüme yoktur.
// Saf veri: Svelte ya da bileşen içe aktarmaz (testler ve Rust'la ortak boylar için).

export interface Size {
  w: number;
  h: number;
}

export interface TabDef {
  id: string;
  /** Simge çubuğundaki ipucu ve ekran okuyucu adı. */
  title: string;
  /** true: tek sabit ekran (K11). false: mini → ayrıntı (AI Yöneticisi ve Kokpit). */
  fixed: boolean;
  /** Sabit ekranın (ya da AI ayrıntısının) boyu. Altta boşluk kalmasın diye içeriğe göre kısıldı. */
  size: Size;
}

export const TABS = [
  // Saat düzeninin ana ekranı: yalnız Görünüm › Düzen "Saat" iken görünür, en solda.
  { id: 'clock', title: 'Saat', fixed: true, size: { w: 720, h: 252 } },
  // Kokpit ana ekranı (K2, design/kokpit-karsilama.html §3–4): yalnız Görünüm › Tema "Kokpit" iken ve AI
  // modülü açıkken görünür. Selam satırı, oturum kartları, ajana / Zody'ye yaz kutusu.
  // K3 (kokpit-ust-ve-ilk-acilis.html §2 A): üzerine gelince önce mini (AI minisiyle aynı boy) "öne çıkan iş",
  // tıklayınca tam ekran. Onay varken mini yalnız onayı gösterir (Island.svelte).
  { id: 'cockpit', title: 'Kokpit', fixed: false, size: { w: 720, h: 336 } },
  // Gelenler (K4, tema-kokpit.html "Gelenler yalnız Kokpit'te"): biten/duran oturumlar, hatalar ve verilen onaylar.
  // Yalnız Kokpit teması ve AI modülü açıkken görünür.
  { id: 'inbox', title: 'Gelenler', fixed: true, size: { w: 720, h: 360 } },
  // Bağlam (K4, tema-kokpit.html "Raf + Yaz bir arada"): solda raf, sağda sık istemler. Yalnız Kokpit'te.
  { id: 'context', title: 'Bağlam', fixed: true, size: { w: 720, h: 320 } },
  { id: 'ai', title: 'AI Yöneticisi', fixed: false, size: { w: 720, h: 440 } },
  { id: 'music', title: 'Müzik ve kontroller', fixed: true, size: { w: 720, h: 296 } },
  { id: 'today', title: 'Bugün', fixed: true, size: { w: 720, h: 344 } },
  // Yapılacaklar (Z6, S3 kararı): tek liste, proje etiketi ve süzgeç. Bugün modülüyle birlikte açılır; her temada
  // kendi üst bar sekmesi (Kokpit'e Z9'da geldi).
  { id: 'todos', title: 'Yapılacaklar', fixed: true, size: { w: 720, h: 320 } },
  // Ajanda (Faz 5b, eskiz paket 2 §1–3): Sıradaki + Gün/Ay, saat çizelgesi ya da ay ızgarası, haftalık şerit.
  { id: 'agenda', title: 'Ajanda', fixed: true, size: { w: 720, h: 440 } },
  // Modlar (Faz 5a, eskiz paket 2 §4–5): solda mod listesi, sağda süre/eylemler ya da açık modun halkası.
  { id: 'modes', title: 'Modlar', fixed: true, size: { w: 720, h: 360 } },
  // Mail (Faz 5b, eskiz paket 2 §6): hesap seçici, Birincil / Güncellemeler / Tanıtımlar kartları.
  { id: 'mail', title: 'Mail', fixed: true, size: { w: 720, h: 372 } },
  { id: 'pc', title: 'Bilgisayar', fixed: true, size: { w: 720, h: 244 } },
  { id: 'shelf', title: 'Dosya rafı', fixed: true, size: { w: 720, h: 360 } },
  { id: 'zody', title: 'Zody ile konuş', fixed: true, size: { w: 720, h: 360 } },
  // Sade B Faz 3 (30.11.2026): Zodymetre kendi sayfası (Gün grubunda), uygulama kısayolları üst çubuktan Araçlar'a.
  { id: 'meters', title: 'Zodymetre', fixed: true, size: { w: 720, h: 280 } },
  { id: 'apps', title: 'Uygulamalar', fixed: true, size: { w: 720, h: 220 } },
] as const satisfies readonly TabDef[];

/** Yalnız küçük temanın (Sade, lib/sade.ts) ekranları: grupları yok, diğer temalarda hiç görünmez. */
export const COMPACT_TABS = [
  { id: 'github', title: 'GitHub', fixed: true, size: { w: 420, h: 196 } },
  { id: 'more', title: 'Diğer', fixed: true, size: { w: 420, h: 196 } },
] as const satisfies readonly TabDef[];

export type Tab = (typeof TABS)[number]['id'] | (typeof COMPACT_TABS)[number]['id'];

/** Simge çubuğundaki sıra. */
export const TAB_IDS: readonly Tab[] = TABS.map(t => t.id);

const BY_ID = new Map<Tab, TabDef>([...TABS, ...COMPACT_TABS].map(t => [t.id, t]));

export function tabDef(id: Tab): TabDef {
  return BY_ID.get(id) ?? BY_ID.get('ai')!;
}

/** Sabit ekran mı (mini yok, doğrudan tam ekran)? */
export function isFixed(id: Tab): boolean {
  return tabDef(id).fixed;
}

export function isTab(value: unknown): value is Tab {
  return typeof value === 'string' && BY_ID.has(value as Tab);
}

/** Görünen sekmeler, kayıttaki sırayla. Kapalı modülün sekmesi listede yoktur. */
export function visibleTabs(enabled: Partial<Record<Tab, boolean>>): Tab[] {
  return TAB_IDS.filter(id => enabled[id]);
}
