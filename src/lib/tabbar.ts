// T2 Sekmeler teması (design/tema-sekmeler.html §1; A yönü design/sekmeler-v2.html): üstte tek sıra sekme, grup ve
// alt sayfa yok; seçili sekme adını yazar, diğerleri simge. Sıra Ayarlar › Modüller'den (`modules.order`, T1); ilk sekme her zaman Zody'nin yüzü (AI Yöneticisi).
// GitHub'ın kendi sekmesi yok (AI ayrıntısında kaynak olarak açılır) ama bu temada kendi simgesi var.
// Saf veri ve fonksiyonlar (tests/tabbar.test.ts); Svelte içe aktarmaz.

import { orderedTabs, ordered } from './modules';
import type { Tab } from './tabs';

/** Çubuktaki bir simge: bir sekme ya da (Sekmeler'de AI ekranında açılan) GitHub kaynağı. */
export type BarItem = Tab;

/** Uzun adlar (ipucu ve ekran okuyucu). */
const TITLES: Partial<Record<BarItem, string>> = {
  ai: 'AI Yöneticisi',
  music: 'Müzik ve kontroller',
  apps: 'Sabitlenenler',
  github: 'GitHub',
  zody: 'Zody ile konuş',
};

export function itemTitle(item: BarItem, fallback: string): string {
  return TITLES[item] ?? fallback;
}

/** Seçili sekmenin çubukta yazan kısa adı. */
const NAMES: Partial<Record<BarItem, string>> = {
  ai: 'AI',
  zody: 'Zody',
  music: 'Müzik',
  shelf: 'Raf',
  apps: 'Sabitler',
  github: 'GitHub',
};

export function itemName(item: BarItem, fallback: string): string {
  return NAMES[item] ?? fallback;
}

/** Görünen sekmeler Modüller sırasıyla; AI (varsa) en başta. Zody ile sohbet, kullanıcı Modüller'de elle bir sıra
 *  kaydetmediyse AI'nın hemen arkasında (varsayılan sırada AI grubunun sonunda, çubuğun öbür ucunda kalıyordu). */
export function flatTabs(order: readonly string[] | undefined, visible: readonly Tab[]): Tab[] {
  const tabs = orderedTabs(order, visible).filter(t => visible.includes(t));
  const head: Tab[] = tabs.filter(t => t === 'ai');
  if (!order?.length && tabs.includes('zody')) head.push('zody');
  return [...head, ...tabs.filter(t => !head.includes(t))];
}

/** Çubuğun simgeleri: sekmeler (zaten `flatTabs` sırasında) ve GitHub açıksa Modüller sırasındaki yerinde:
 *  kendinden önceki modüllerin çubukta duran son sekmesinin hemen arkasında (yoksa AI'nın arkasında, o da yoksa başta). */
export function barItems(order: readonly string[] | undefined, tabs: readonly Tab[], github: boolean): BarItem[] {
  const items: BarItem[] = [...tabs];
  if (!github) return items;
  const rows = ordered(order);
  const before = rows.slice(0, rows.findIndex(r => r.id === 'github')).flatMap(r => r.tabs).filter(t => t !== 'ai' && items.includes(t));
  const last = before.length ? Math.max(...before.map(t => items.indexOf(t))) : items[0] === 'ai' ? 0 : -1;
  items.splice(last + 1, 0, 'github');
  return items;
}

/** Simge kutusu (px) ve en dar ara. */
export const ICON = 32;
export const MIN_GAP = 2;
export const MAX_GAP = 10;

/** Seçili sekmenin adına ayrılan pay (en uzunu "Yapılacaklar"). Her sekmede aynı: geçişte görünen simge sayısı oynamaz. */
export const NAME_ROOM = 92;
/** AI sekmesindeki oturum noktalarının kapladığı yer (6 px nokta, 3 px ara, simgeyle 5 px boşluk). */
export const dotsRoom = (n: number) => (n > 0 ? n * 9 + 6 : 0);

/** Çubuğun sağındaki sabit uygulama (24 px + 4 px ara); yer dar olsa da ilk PIN_MIN tanesi durur, en çok PIN_MAX. */
export const PIN = 28;
export const PIN_MIN = 3;
export const PIN_MAX = 10;

/** Sekmeler ve seçili ad yerleştikten sonra kaç sabit uygulama sığar. `width`: sekmeler ile uygulamaların ortak yeri. */
export function pinCount(apps: number, tabs: number, width: number): number {
  const free = width - tabs * ICON - Math.max(0, tabs - 1) * MIN_GAP - 8;
  return Math.min(apps, PIN_MAX, Math.max(PIN_MIN, Math.floor(free / PIN)));
}

/** `n` simge `width` px'e sığar mı; sığmazsa kaç simge görünür ("…" düğmesi de bir yer kaplar) ve ara kaç px. */
export function fit(n: number, width: number): { shown: number; more: boolean; gap: number } {
  if (n <= 0) return { shown: 0, more: false, gap: MAX_GAP };
  const need = (k: number, gap: number) => k * ICON + (k - 1) * gap;
  if (need(n, MIN_GAP) <= width) {
    const gap = n > 1 ? Math.min(MAX_GAP, Math.floor((width - n * ICON) / (n - 1))) : MAX_GAP;
    return { shown: n, more: false, gap: Math.max(MIN_GAP, gap) };
  }
  // "…" de bir simge yeri: k + 1 kutu en dar arayla sığmalı.
  let k = n - 1;
  while (k > 1 && need(k + 1, MIN_GAP) > width) k--;
  return { shown: k, more: true, gap: MIN_GAP };
}

/** Sırayla geçiş: ileri (1) ya da geri (-1), uçlarda sarar. Şu anki simge listede yoksa ileri ilkine, geri sonuncuya. */
export function nextItem(items: readonly BarItem[], current: BarItem, dir: 1 | -1): BarItem | null {
  if (!items.length) return null;
  const i = items.indexOf(current);
  if (i < 0) return dir > 0 ? items[0]! : items[items.length - 1]!;
  return items[(i + dir + items.length) % items.length]!;
}

/** Açık ekranın simgesi: AI ayrıntısında GitHub kaynağı açıksa GitHub. */
export function currentItem(tab: Tab, source: string | null): BarItem {
  return tab === 'ai' && source === 'github' ? 'github' : tab;
}
