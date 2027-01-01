// Modüller ayar sayfası (T1, design/tema-sekmeler.html §5): her modül tek satır. "AI kullanmıyorum" tek
// anahtarı AI ile ilgili bütün modülleri kapatır; kapatmadan önce hangilerinin açık olduğu `modules.aiRestore`
// içinde saklanır, anahtar geri alınınca aynen döner. Sıra (`modules.order`) sürükle-bırakla değişir; bugünkü
// gruplu temalar sırayı kullanmaz, yeni Sekmeler teması (T2) `orderedTabs` ile okur.
// Saf veri ve fonksiyonlar (tests/modules.test.ts); Svelte içe aktarmaz.

import type { Tab } from './tabs';
import { isPart, partOn, setWidget, widgetFlag } from './parts';
import { metersOn, pinsOn, todosOn, type Settings } from './types';

export type ModuleGroup = 'gunluk' | 'masaustu' | 'hesaplar' | 'ai';

export type ModuleId = 'music' | 'today' | 'todos' | 'meters' | 'agenda' | 'modes' | 'water' | 'weather' | 'shelf' | 'pins' | 'system' | 'widgets' | 'dock' | 'mail' | 'github' | 'agents' | 'zodyChat' | 'brain' | 'usage';

export interface ModuleRow {
  id: ModuleId;
  group: ModuleGroup;
  title: string;
  /** Tek satırlık açıklama. */
  text: string;
  /** Ayarlar simgesi (settings/Icon.svelte). */
  icon: string;
  /** "AI kullanmıyorum" açıkken kapanır ve kilitlenir. */
  ai?: boolean;
  /** Adadaki sekmeleri (T2'de sekme sırası). GitHub ve kullanım takibinin kendi sekmesi yok. */
  tabs: readonly Tab[];
  /** Açmak için önce kurulum gerekir (Kaynaklar sayfası). */
  setup?: boolean;
}

export const MODULE_GROUPS: readonly { id: ModuleGroup; title: string }[] = [
  { id: 'gunluk', title: 'Günlük' },
  { id: 'masaustu', title: 'Masaüstü' },
  { id: 'hesaplar', title: 'Hesaplar' },
  { id: 'ai', title: 'AI' },
];

export const MODULES: readonly ModuleRow[] = [
  { id: 'music', group: 'gunluk', title: 'Müzik ve kontroller', text: 'Çalan şarkı; Wi-Fi, Bluetooth ve ses düzeyi.', icon: 'music', tabs: ['music'] },
  { id: 'today', group: 'gunluk', title: 'Bugün', text: 'Saat, sabah notu ve günün planı.', icon: 'clock', tabs: ['today'] },
  { id: 'todos', group: 'gunluk', title: 'Yapılacaklar', text: 'İş listenin ayrı sekmesi. Kapatınca liste Bugün\'de ve widget\'ında kalır.', icon: 'plan', tabs: ['todos'] },
  { id: 'meters', group: 'gunluk', title: 'Zodymetre', text: 'Adlı ve renkli zamanlayıcılar. Adada kapatınca widget\'ı çalışmaya devam eder.', icon: 'timer', tabs: ['meters'] },
  { id: 'agenda', group: 'gunluk', title: 'Ajanda', text: 'Saat saat planlar ve hatırlatmalar.', icon: 'today', tabs: ['agenda'] },
  { id: 'modes', group: 'gunluk', title: 'Modlar', text: 'Çalışma, ders, uyku, oyun: bildirim süzgeci ve odak.', icon: 'moon', tabs: ['modes'] },
  { id: 'water', group: 'gunluk', title: 'Su ve mola', text: 'Arada "bir bardak su?" der; dokununca bardak sayılır.', icon: 'drop', tabs: [] },
  { id: 'weather', group: 'gunluk', title: 'Hava durumu', text: 'Seçtiğin şehrin havası (Open-Meteo); konum izni istenmez.', icon: 'sun', tabs: [] },
  { id: 'shelf', group: 'masaustu', title: 'Dosya rafı', text: 'Dosyayı adaya bırak, sonra istediğin yere sürükle.', icon: 'tray', tabs: ['shelf'] },
  // Sekmesi (`apps`) sıradan bağımsız, hep sonda: `tabs` bu yüzden boş.
  { id: 'pins', group: 'masaustu', title: 'Sabitlenenler', text: 'Sabitlediğin uygulamalar adada; kapatınca liste ve Dock değişmez.', icon: 'pin', tabs: [] },
  { id: 'system', group: 'masaustu', title: 'Bilgisayar', text: 'CPU, GPU ve RAM; yalnız ekrandayken ölçülür.', icon: 'pc', tabs: ['pc'] },
  { id: 'widgets', group: 'masaustu', title: 'Masaüstü widget\'ları', text: 'Saat, yapılacaklar, sistem gibi küçük kartlar masaüstünde durur.', icon: 'pc', tabs: [] },
  { id: 'dock', group: 'masaustu', title: 'Dock (deneme)', text: 'Windows görev çubuğunun yerine Zodyvel çubuğu; kapalı gelir, kapatınca eskisi geri gelir.', icon: 'pc', tabs: [] },
  { id: 'mail', group: 'hesaplar', title: 'Mail', text: 'Okunmamış postalar (Gmail, IMAP).', icon: 'mail', tabs: ['mail'], setup: true },
  { id: 'github', group: 'hesaplar', title: 'GitHub', text: 'CI, PR ve depoların.', icon: 'branch', tabs: [], setup: true },
  { id: 'agents', group: 'ai', title: 'AI Yöneticisi', text: 'Claude Code ve Codex oturumları, onaylar ve Kokpit.', icon: 'ai', ai: true, tabs: ['ai', 'cockpit', 'inbox', 'context'] },
  { id: 'zodyChat', group: 'ai', title: 'Zody ile konuş', text: 'Yazarak komut ver; Zody\'nin işleri buradan başlar.', icon: 'spark', ai: true, tabs: ['zody'] },
  { id: 'brain', group: 'ai', title: 'Zody asistanı', text: 'Yaz ya da söyle, iş yaptır (deneysel).', icon: 'spark', ai: true, tabs: [] },
  { id: 'usage', group: 'ai', title: 'Kullanım ve limit', text: 'Claude kullanımı ve tahmini maliyet, yerel kayıtlardan.', icon: 'chart', ai: true, tabs: [] },
];

export const AI_MODULES: readonly ModuleId[] = MODULES.filter(m => m.ai).map(m => m.id);

/** Modül açık mı? Mail ve GitHub, Kaynaklar ana anahtarına da bağlı. */
export function isOn(s: Settings, id: ModuleId): boolean {
  if (isPart(id)) return partOn(s, id);
  const m = s.modules;
  const f = s.features;
  switch (id) {
    case 'today':
    case 'modes':
      return m[id];
    case 'pins':
      return pinsOn(m);
    case 'brain':
      return m.brain ?? false;
    case 'shelf':
      return f.shelf;
    case 'mail':
      return f.sources && f.sourceMail;
    case 'zodyChat':
      return f.zodyChat;
    case 'widgets':
      return f.widgets;
    case 'dock':
      // Dock'un ayarı kendi dosyasında (dock.json): Modüller sayfası `dock_get` ile okur.
      return false;
  }
}

/** Adada kapalı modülün widget'ı: açık, kapalı ya da (adada açıksa, widget'ı yoksa) null. AI kilitliyken sorulmaz. */
export function widgetOnly(s: Settings, id: ModuleId): 'on' | 'off' | null {
  if (!isPart(id) || partOn(s, id) || (noAi(s) && AI_MODULES.includes(id))) return null;
  return widgetFlag(s, id) ? 'on' : 'off';
}

/** Modülü aç/kapat (ayar kopyası üzerinde; kaydetmeyi çağıran yapar). */
export function setOn(s: Settings, id: ModuleId, on: boolean): void {
  const m = s.modules;
  const f = s.features;
  // Adada kapatmak widget'ı kapatmaz; açmak ikisini de açar.
  if (isPart(id)) setWidget(s, id, on || widgetFlag(s, id));
  switch (id) {
    case 'today':
      // Eski ayarda Yapılacaklar ve Zodymetre alanı yok: Bugün değişince onlar da değişmesin.
      for (const part of ['todos', 'meters'] as const) setWidget(s, part, widgetFlag(s, part));
      m.todos = todosOn(m);
      m.meters = metersOn(m);
      m.today = on;
      return;
    case 'music':
    case 'todos':
    case 'meters':
    case 'pins':
    case 'agenda':
    case 'modes':
    case 'system':
    case 'agents':
    case 'brain':
      m[id] = on;
      return;
    case 'shelf':
      f.shelf = on;
      return;
    case 'mail':
      f.sourceMail = on;
      if (on) f.sources = true;
      return;
    case 'github':
      f.sourceGithub = on;
      if (on) f.sources = true;
      return;
    case 'zodyChat':
      f.zodyChat = on;
      return;
    case 'water':
      f.water = on;
      return;
    case 'widgets':
      f.widgets = on;
      return;
    case 'weather':
      f.widgetWeather = on;
      return;
    case 'dock':
      return;
    case 'usage':
      f.usage = on;
      return;
  }
}

/** Eski ayar dosyalarında alan yok: kapalı sayılır. */
export function noAi(s: Settings): boolean {
  return s.modules.noAi ?? false;
}

/** Hiç kayıt yokken geri alınca açılacaklar (varsayılan ayarlarla aynı; asistan deneysel olduğu için kapalı kalır). */
const AI_DEFAULTS: readonly ModuleId[] = ['agents', 'zodyChat', 'usage'];

/** "AI kullanmıyorum": açıkken AI modülleri kapanır, kapatılınca önceki hâlleri döner. */
export function setNoAi(s: Settings, value: boolean): void {
  if (value === noAi(s)) return;
  if (value) {
    s.modules.aiRestore = AI_MODULES.filter(id => isOn(s, id));
    for (const id of AI_MODULES) setOn(s, id, false);
    s.modules.noAi = true;
  } else {
    const saved = (s.modules.aiRestore ?? []).filter((id): id is ModuleId => AI_MODULES.includes(id as ModuleId));
    for (const id of saved.length ? saved : AI_DEFAULTS) setOn(s, id, true);
    s.modules.aiRestore = [];
    s.modules.noAi = false;
  }
}

/** Kullanıcının sırasıyla modüller; sırada olmayan (yeni eklenen) modül varsayılan yerinde, sonda kalır. Bugün'den
 *  ayrılan Yapılacaklar ve Zodymetre, eski sırada Bugün'ün hemen arkasındadır. */
export function ordered(order: readonly string[] | undefined, rows: readonly ModuleRow[] = MODULES): ModuleRow[] {
  const at = new Map((order ?? []).map((id, i) => [id, i]));
  const today = at.get('today');
  if (today !== undefined) for (const [id, by] of [['todos', 0.3], ['meters', 0.6]] as const) if (!at.has(id)) at.set(id, today + by);
  const rank = (r: ModuleRow, i: number) => at.get(r.id) ?? order!.length + i;
  return rows
    .map((r, i) => ({ r, k: order ? rank(r, i) : i }))
    .sort((a, b) => a.k - b.k)
    .map(x => x.r);
}

/** `id` modülünü kendi grubu içinde `to` sırasına taşır; yeni tam sırayı (bütün modüller) döndürür. */
export function move(order: readonly string[] | undefined, id: ModuleId, to: number): ModuleId[] {
  const all = ordered(order).map(r => r.id);
  const row = MODULES.find(r => r.id === id);
  if (!row) return all;
  const peers = all.filter(x => MODULES.find(r => r.id === x)!.group === row.group);
  const from = peers.indexOf(id);
  const target = Math.max(0, Math.min(peers.length - 1, to));
  if (from === target) return all;
  peers.splice(from, 1);
  peers.splice(target, 0, id);
  // Gruplar yerinde kalır; yalnız bu grubun üyeleri yeni sırayla yerleşir.
  let k = 0;
  return all.map(x => (MODULES.find(r => r.id === x)!.group === row.group ? peers[k++]! : x));
}

/** T2 (Sekmeler teması) için: modül sırasına göre sekme sırası. Modüle bağlı olmayan sekmeler (Saat,
 *  Uygulamalar) sonda, kayıttaki sırayla. Görünürlük ayrıca `visibleTabs` ile süzülür. */
export function orderedTabs(order: readonly string[] | undefined, all: readonly Tab[]): Tab[] {
  const tabs = ordered(order).flatMap(r => r.tabs);
  const rest = all.filter(t => !tabs.includes(t));
  return [...tabs.filter(t => all.includes(t)), ...rest];
}

/** Yapay zekâ kapalıyken açılmayan ayar sayfaları (Settings.svelte onların yerine Yapay zekâ sayfasını açar). */
export const AI_PAGES = ['limit', 'zody', 'isler'] as const;

/** Sekmesi olan modülü adadaki sırada `to` yerine taşır (küme sınırı yok); sekmesi olmayanlar yerinde kalır. Yeni tam
 *  sırayı döndürür. */
export function moveTab(order: readonly string[] | undefined, id: ModuleId, to: number): ModuleId[] {
  const all = ordered(order);
  const tabs = all.filter(r => r.tabs.length).map(r => r.id);
  const from = tabs.indexOf(id);
  if (from >= 0) {
    tabs.splice(from, 1);
    tabs.splice(Math.max(0, Math.min(tabs.length, to)), 0, id);
  }
  let k = 0;
  return all.map(r => (r.tabs.length ? tabs[k++]! : r.id));
}
