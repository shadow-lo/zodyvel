// Adanın kademeli açılma kuralları. Saf fonksiyon: zamanlayıcı ve pencere işi Island.svelte'de.
//
// 0 siyah şerit · 1 mini (üzerine gelince) · 2 ayrıntı (mininin ortasına tıklayınca)
// Üstteki simge çubuğu hangi bölümün açık olduğunu seçer (tab). Sekmeler `tabs.ts` kaydından gelir.
// K11: mini → ayrıntı iki aşaması yalnız AI Yöneticisi'nde. Sabit sekmeler (müzik, Bugün, Saat…)
// her zaman seviye 2'de, tek ekran olarak açılır; onlarda 'open' ve 'shrink' bir şey yapmaz. Sabit bir
// ekrandan AI sekmesine geçilince mini AI açılır.
// Dosya rafı bölümü ('shelf') yalnız rafta dosya varken ya da adaya dosya sürüklenirken görünür.
// Zody sohbeti ('zody', Yeni görünüm + özellik): yazarken ya da dinlerken fare çıksa da kapanmaz (Island.svelte).
// Ada kapalıyken gelen onay/soru adayı açmaz: çentik Zody'li bir bildirime dönüşür (bkz. notice.ts),
// üzerine gelince ya da tıklayınca ilgili bölüm açılır. Ada açıkken gelirse AI bölümüne geçilir.
// Yazma sahnesi (`write`): mini AI'nın yerinde açılır (✎ ya da kısayol). Fare uzaklaşınca kapanmaz
// (yazarken imleç kayabilir); Esc mini AI'ya döner, dışarı tıklama kapatır.

import { isFixed, type Tab } from './tabs';

export type { Tab };
export type Level = 0 | 1 | 2;

/** Bir sekmenin açıkken durduğu seviye: sabit sekme 2, AI bölümü mini (1) ya da `keep`. */
function levelFor(tab: Tab, keep: Level = 1): Level {
  return isFixed(tab) ? 2 : keep;
}

export interface IslandState {
  level: Level;
  tab: Tab;
  /** Yazma sahnesi açık (yalnız seviye 1, AI bölümü). Kapalıyken alan hiç yoktur. */
  write?: true;
  /** Arama çubuğu açık (F6; seviye 1, AI bölümünün yerinde). Yazma sahnesiyle aynı anda olmaz. */
  search?: true;
  /** Profil şeridi açık (seviye 1, AI bölümünün yerinde): görünüm profili seçilir. */
  profiles?: true;
}

export type IslandInput =
  /** `tab`: üzerine gelince açılacak bölüm (müzik çalıyorsa 'music'). */
  | { type: 'hover'; tab: Tab }
  /** Simge çubuğundan ya da yan alandan bölüm seçimi; seviye korunur (şeritteyse mini açılır). */
  | { type: 'tab'; tab: Tab }
  /** Mininin ortasına tıklama: ayrıntı. */
  | { type: 'open' }
  /** Ayrıntıdaki ‹ geri (Kaynaklar Mail/GitHub): miniye dön. Fare tekerleği adayı büyütüp küçültmez. */
  | { type: 'shrink' }
  | { type: 'leave' }
  | { type: 'outside' }
  | { type: 'escape' }
  /** Yeni onay isteği ya da soru geldi. `tab: 'cockpit'` (Kokpit teması): onay Kokpit minisinde, tek başına. */
  | { type: 'attention'; tab?: Tab }
  | { type: 'hide' }
  /** Genel kısayol: kapalıyken mini açar, açıkken küçültür. */
  | { type: 'toggle'; tab: Tab }
  /** ✎ ya da yazma kısayolu: yazma sahnesini açar; sahne açıkken kısayol adayı kapatır. */
  | { type: 'write' }
  /** Sahnedeki ‹ ya da gönderimden sonra: mini AI'ya dönüş. */
  | { type: 'back' }
  /** Küçük tema (Sade): büyük ekran gereği değişti (sığmayan istek geldi ya da cevaplandı); yalnız seviye yeniden bulunur. */
  | { type: 'fit' }
  /** Arama çubuğu kısayolu: çubuğu açar; açıkken adayı kapatır. */
  | { type: 'search' }
  /** Profil şeridi; açıkken yeniden gelirse bir şey değişmez (kısayol seçimi ilerletir, router.svelte.ts). */
  | { type: 'profiles' };

export const initial: IslandState = { level: 0, tab: 'ai' };

const plain = ({ level, tab }: IslandState): IslandState => ({ level, tab });
const closed = (state: IslandState): IslandState => ({ ...plain(state), level: 0 });

/** T2 Sekmeler teması (`flat`): mini seviye yok; her sekme (AI dahil) açılınca doğrudan panel (seviye 2). Yazma
 *  sahnesi ve arama çubuğu kendi seviyelerinde kalır. `welcome` açıksa yalnız AI sekmesi mini (karşılama) kalır.
 *  `compact` (Sade): bütün sekmeler seviye 1'de; yalnız isteği küçük ekrana sığmayan bölüm (`big`: AI ya da Zody) seviye 2. */
export function step(state: IslandState, input: IslandInput, flat = false, welcome = false, compact: { big: readonly Tab[] } | null = null): IslandState {
  const next = stepOnce(state, input);
  if (compact) {
    if (next.level === 0 || next.write || next.search || next.profiles) return next;
    const level: Level = compact.big.includes(next.tab) ? 2 : 1;
    return next.level === level ? next : { ...next, level };
  }
  // `welcome` (Sekmeler › Açılış ekranı "Karşılama Ekranı"): ilk sekme (AI) mini kalır; karşılama ekranıdır, tıklayınca
  // AI ayrıntısı (seviye 2) açılır. Diğer sekmeler zaten sabit (seviye 2).
  if (flat && welcome && next.tab === 'ai') return next;
  return flat && next.level === 1 && !next.write && !next.search && !next.profiles ? { ...next, level: 2 } : next;
}

function stepOnce(state: IslandState, input: IslandInput): IslandState {
  if (state.write) return writing(state, input);
  if (state.search || state.profiles) return searching(state, input);
  switch (input.type) {
    case 'hover':
      return state.level === 0 ? { ...state, level: levelFor(input.tab), tab: input.tab } : state;
    case 'tab':
      // Kokpit (K3): şeritten gelince mini, açık adada (miniden ya da başka sayfadan) tam ana ekran.
      if (input.tab === 'cockpit') return { ...state, tab: 'cockpit', level: state.level === 0 ? 1 : 2 };
      // AI'nın kendi seviyesi korunur (mini ya da ayrıntı); sabit ekrandan ya da şeritten gelince mini.
      return { ...state, tab: input.tab, level: levelFor(input.tab, state.level === 0 || isFixed(state.tab) ? 1 : state.level) };
    case 'open':
      return state.level >= 1 ? { ...state, level: 2 } : state;
    case 'shrink':
      return state.level === 2 && !isFixed(state.tab) ? { ...state, level: 1 } : state;
    case 'leave':
    case 'outside':
    case 'escape':
    case 'hide':
      return closed(state);
    case 'attention':
      // Kapalıyken çentik bildirimi gösterilir; açıkken onay AI bölümünde görünür (seviye korunur:
      // sabit bir ekrandan gelince AI ayrıntısı, minideyken mini). Kokpit'te (K3) hangi sayfada olunursa
      // olunsun Kokpit minisi açılır: ada yalnız onayı gösterir.
      if (state.level === 0) return state;
      return input.tab === 'cockpit' ? { level: 1, tab: 'cockpit' } : { ...state, tab: 'ai' };
    case 'toggle':
      return state.level === 0 ? { ...state, level: levelFor(input.tab), tab: input.tab } : closed(state);
    case 'search':
      return { level: 1, tab: 'ai', search: true };
    case 'profiles':
      return { level: 1, tab: 'ai', profiles: true };
    case 'write':
      return { level: 1, tab: 'ai', write: true };
    case 'back':
    case 'fit':
      return state;
  }
}

function writing(state: IslandState, input: IslandInput): IslandState {
  switch (input.type) {
    case 'leave':
    case 'hover':
    case 'shrink':
    case 'attention':
    case 'fit':
      return state;
    case 'escape':
    case 'back':
      return { level: 1, tab: 'ai' };
    case 'tab':
      return { level: levelFor(input.tab), tab: input.tab };
    case 'open':
      return { level: 2, tab: 'ai' };
    case 'search':
      return { level: 1, tab: 'ai', search: true };
    case 'profiles':
      return { level: 1, tab: 'ai', profiles: true };
    case 'write':
    case 'toggle':
    case 'outside':
    case 'hide':
      return closed(state);
  }
}

// Arama çubuğu: fare uzaklaşınca kapanmaz (yazarken imleç kayabilir); Esc, dışarı tıklama ve kısayol kapatır.
// Dönülecek mini sahne yok: geri de kapatır. Bir sekme seçilirse o açılır. Profil şeridi de aynı kurala uyar.
function searching(state: IslandState, input: IslandInput): IslandState {
  switch (input.type) {
    case 'leave':
    case 'hover':
    case 'shrink':
    case 'attention':
    case 'open':
    case 'fit':
      return state;
    case 'write':
      return { level: 1, tab: 'ai', write: true };
    case 'tab':
      return { level: levelFor(input.tab), tab: input.tab };
    case 'search':
      return state.search ? closed(state) : { level: 1, tab: 'ai', search: true };
    case 'profiles':
      return state.profiles ? state : { level: 1, tab: 'ai', profiles: true };
    case 'escape':
    case 'back':
    case 'toggle':
    case 'outside':
    case 'hide':
      return closed(state);
  }
}

/** Fare uzaklaşınca kapanmadan önceki bekleme; ayrıntı ekranında daha toleranslı. */
export function leaveDelay(level: Level): number {
  return level <= 1 ? 320 : 700;
}
