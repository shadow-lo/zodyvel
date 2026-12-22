// Sekme grupları (sade tasarım B, Faz 3; design/sade-B-v2.html): üst çubukta 10 sekme yerine
// Zody │ AI · Medya · Gün · Araçlar. Her grubun alt sayfaları çubuğun içinde renksiz yazı olarak durur.
// Sekme kimlikleri (lib/tabs.ts) değişmedi: kısayollar, ayarlar ve Rust aynı adlarla çalışır; grup yalnız
// görünüm. Saf veri ve fonksiyonlar (testli).
//
// Kokpit teması (K1, design/tema-kokpit.html + kokpit-ust-ve-ilk-acilis.html): tema = düzen
// (appearance.layout). Kokpit'te sıra Kokpit · Bağlam · Medya · Gün · Araçlar · Zody; AI grubu yerine
// Kokpit (bugün AI Oturumlar, K2'de kendi ana ekranı), Raf + Yaz "Bağlam"da. K4: Kokpit'ten sonra Gelenler
// (Kokpit · Gelenler · Bağlam · Medya · Gün · Araçlar · Zody).
import { tabDef, type Tab } from './tabs';
import { themeOf } from './theme';
import type { Layout } from './types';

//
// Z5 (Zody teması üst barı, design/zody-tema.html): Zody ve Saat'te sıra Zody · AI · Yapılacaklar · Medya · Gün ·
// Araçlar. "Zody" ilk açılan alandır (AI minisi, Dots'lu Zody); Zody'ye ikinci dokunuş sohbeti açar.
// Z6: "Yapılacaklar" kendi listesini açar (tek liste, proje etiketi, süzgeç); Bugün ekranı Gün'e döndü. Gruplar
// sırayla döner (`nextGroup`).
export type GroupId = 'zody' | 'ai' | 'todo' | 'media' | 'day' | 'tools' | 'cockpit' | 'inbox' | 'context';
/** Alt sayfa: bir sekme ya da sekme olmayan üç hedef (GitHub kaynağı ayrıntısı, yazma sahnesi; 'home': Zody/Saat'te ilk açılan alan, AI minisi). */
export type Sub = Tab | 'github' | 'write' | 'home';

export interface GroupDef {
  id: GroupId;
  title: string;
  subs: readonly Sub[];
  /** Tek sayfa gibi davranır (K2): alt sayfa satırı yok, gruba dokunmak hep ilk sayfayı açar; diğer alt
   *  sayfalara yalnız ekranın kendi düğmeleriyle gidilir (Kokpit › oturum kartındaki "Aç" → AI ayrıntısı). */
  single?: boolean;
}

export const GROUPS: readonly GroupDef[] = [
  // Z5: tek sayfa; giriş ilk açılan alan ('home', yalnız Zody/Saat ve AI modülü açıkken), yoksa sohbet.
  { id: 'zody', title: 'Zody', subs: ['home', 'zody'], single: true },
  // 'cockpit', 'inbox' ve 'context' yalnız Kokpit temasında görünür; burada yalnız "her sekme bir grupta" kuralı için.
  { id: 'ai', title: 'AI', subs: ['ai', 'cockpit', 'inbox', 'context', 'shelf', 'write'] },
  // Z5 (S2 kararı) + Z6: Yapılacaklar listesi kendi sekmesinde.
  { id: 'todo', title: 'Yapılacaklar', subs: ['todos'] },
  // R3: Medya tek sayfa (Çalan + Kontroller birlikte); alt sayfa satırı yok.
  { id: 'media', title: 'Medya', subs: ['music'], single: true },
  // Kullanıcı (30.11.2026): Zodymetre Gün'de (önce Araçlar'daydı, deneyince geri aldı); uygulama kısayolları
  // Araçlar › Uygulamalar'da.
  { id: 'day', title: 'Gün', subs: ['clock', 'today', 'meters', 'agenda', 'mail'] },
  { id: 'tools', title: 'Araçlar', subs: ['modes', 'pc', 'apps', 'github'] },
];

/** Yalnız Kokpit temasındaki gruplar. */
const COCKPIT_ONLY: readonly GroupDef[] = [
  // K2: Kokpit ana ekranı; AI ayrıntısı kartlardaki "Aç" ile açılır, grupta alt sayfa satırı yok.
  { id: 'cockpit', title: 'Kokpit', subs: ['cockpit', 'ai'], single: true },
  // K4: Gelenler tek sayfa (sekme yalnız Kokpit + AI modülü açıkken var).
  { id: 'inbox', title: 'Gelenler', subs: ['inbox'] },
  // K4: Bağlam tek sayfa (Raf + istemler). Raf ekranı yalnız çentiğe dosya bırakılınca, yazma sahnesi "Uzun yaz"la.
  { id: 'context', title: 'Bağlam', subs: ['context', 'shelf', 'write'], single: true },
  // Z9: Yapılacaklar Kokpit'te de kendi sekmesi (Zody'deki 'todo' grubu); Bugün Gün'de kalır.
  { id: 'day', title: 'Gün', subs: ['clock', 'today', 'meters', 'agenda', 'mail'] },
];
const byId = (id: GroupId): GroupDef => [...COCKPIT_ONLY, ...GROUPS].find(g => g.id === id)!;
const COCKPIT: readonly GroupDef[] = (['cockpit', 'inbox', 'context', 'todo', 'media', 'day', 'tools', 'zody'] as const).map(byId);

/** Temaya göre grup sırası. Zody ve Saat aynı grupları kullanır (Saat yalnız Gün'e Saat sayfasını ekler). */
export function groupsFor(layout: Layout = 'zody'): readonly GroupDef[] {
  return themeOf(layout).groups === 'cockpit' ? COCKPIT : GROUPS;
}

const SUB_TITLES: Partial<Record<Sub, string>> = {
  ai: 'Oturumlar',
  cockpit: 'Kokpit',
  inbox: 'Gelenler',
  context: 'Bağlam',
  shelf: 'Raf',
  write: 'Yaz',
  music: 'Çalan',
  zody: 'Sohbet',
  github: 'GitHub',
  home: 'Zody',
};

export function subTitle(sub: Sub): string {
  return SUB_TITLES[sub] ?? tabDef(sub as Tab).title;
}

export interface Reach {
  /** Görünen sekmeler (kapalı modülünkiler yok). */
  tabs: readonly Tab[];
  /** GitHub kaynağı açık. */
  github: boolean;
  /** Yazma sahnesi açık. */
  write: boolean;
  /** Tema (Görünüm); yoksa Zody. */
  layout?: Layout;
}

/** İlk açılan alan Zody grubunda mı (Zody ve Saat; Kokpit'in kendi minisi var). */
const homeInZody = (layout: Layout = 'zody') => themeOf(layout).groups === 'classic';

function reachable(sub: Sub, r: Reach): boolean {
  if (sub === 'home') return homeInZody(r.layout) && r.tabs.includes('ai');
  if (sub === 'github') return r.github;
  if (sub === 'write') return r.write;
  return r.tabs.includes(sub);
}

/** Grubun görünen alt sayfaları; yazma sahnesi yalnız AI oturumları varken anlamlı. */
export function subsOf(group: GroupId, r: Reach): Sub[] {
  const def = groupsFor(r.layout).find(g => g.id === group);
  if (!def) return [];
  const subs = def.subs.filter(s => reachable(s, r));
  return !r.tabs.includes('ai') ? subs.filter(s => s !== 'write') : subs;
}

/** En az bir alt sayfası görünen gruplar. */
export function visibleGroups(r: Reach): GroupDef[] {
  return groupsFor(r.layout).filter(g => subsOf(g.id, r).length > 0);
}

/** Şu anki ekranın grubu ve alt sayfası. `source`: AI ayrıntısında açık kaynak (GitHub). `mini`: ada mini boyda (Zody/Saat'te AI minisi = ilk açılan alan, Zody grubu). */
export function locate(tab: Tab, source: string | null = null, layout: Layout = 'zody', mini = false): { group: GroupId; sub: Sub } {
  if (tab === 'ai' && source === 'github') return { group: 'tools', sub: 'github' };
  if (tab === 'ai' && mini && homeInZody(layout)) return { group: 'zody', sub: 'home' };
  const groups = groupsFor(layout);
  const group = groups.find(g => (g.subs as readonly Sub[]).includes(tab));
  return { group: group?.id ?? groups[0]!.id, sub: tab };
}

/** Grubun birden çok alt sayfası olabilir mi (ayrıntıda alt sayfa satırı; Zody ve Kokpit tek sayfa). */
export function hasSubs(group: GroupId, layout: Layout = 'zody'): boolean {
  const def = groupsFor(layout).find(g => g.id === group);
  return !def?.single && (def?.subs.length ?? 0) > 1;
}

/** Gruba dokununca açılacak alt sayfa: o grupta son açılan (hâlâ görünüyorsa), yoksa ilki. Yazma sahnesi
 *  gruba dokunmakla açılmaz. */
export function entryOf(group: GroupId, r: Reach, last: Sub | null = null): Sub | null {
  const all = subsOf(group, r);
  const subs: Sub[] = all.filter(s => s !== 'write');
  if (groupsFor(r.layout).find(g => g.id === group)?.single) return subs[0] ?? null;
  if (last && subs.includes(last)) return last;
  // Bağlam'da Raf görünmüyorsa tek sayfa Yaz: gruba dokunmak onu açar.
  return subs[0] ?? (group === 'context' ? (all[0] ?? null) : null);
}

/** Z5 sekme döngüsü: görünen gruplarda bir ileri (1) ya da geri (-1); uçlarda başa/sona sarar. Şu anki grup
 *  listede yoksa ileri ilkine, geri sonuncusuna gider. */
export function nextGroup(ids: readonly GroupId[], current: GroupId, dir: 1 | -1): GroupId | null {
  if (!ids.length) return null;
  const i = ids.indexOf(current);
  if (i < 0) return dir > 0 ? ids[0]! : ids[ids.length - 1]!;
  return ids[(i + dir + ids.length) % ids.length]!;
}

/** Tekerlek eşiği: dokunmatik yüzeyin küçük adımları birikir, bir "tık" (~100) tek başına yeter. */
export const WHEEL_STEP = 60;

/** Üst çubukta tekerlek: biriken kaymaya `delta` eklenir; eşiği geçince yön döner ve birikim sıfırlanır.
 *  Yön değişince eski birikim atılır (ters yöndeki küçük kıpırtı adımı geciktirmesin). */
export function wheelStep(acc: number, delta: number): { acc: number; dir: -1 | 0 | 1 } {
  const sum = Math.sign(acc) === -Math.sign(delta) ? delta : acc + delta;
  if (Math.abs(sum) < WHEEL_STEP) return { acc: sum, dir: 0 };
  return { acc: 0, dir: sum > 0 ? 1 : -1 };
}
