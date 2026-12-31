// Gösterge widget'ları: çentikteki rayın halkaları kart olarak. Ad, renk, derece ve limit kuralları rayınkilerdir
// (rail/system.ts, rail/ai.ts); burada yalnız hangilerinin görüneceği ve kartta ne yazacağı var. Saf, testli.
import type { AgentSession, PlanAccount, RailRing, Settings } from '../lib/types';
import { isGaugeWidget, type GaugeWidget, type WidgetId, type WidgetLoad } from './model';
import { AI_RINGS, aiRows, isCodex, second, type AiId, type AiInput, type AiState } from './rail/ai';
import { ordered, SYSTEM_FACES, type RailPrefs } from './rail/kinds';
import { SYSTEM_RINGS, systemRows, type Middle, type SystemId } from './rail/system';

/** Rust `rings.rs` `gauges()` ile aynı sıra. */
export const GAUGE_RINGS = [...SYSTEM_RINGS, ...AI_RINGS] as const;
export type GaugeId = SystemId | AiId;
/** Halkaların ortası: raydaki seçeneklerle aynı. AI halkalarının ortasında her zaman Zody durur. */
export const GAUGE_FACES = SYSTEM_FACES;

export interface GaugePrefs {
  rings: RailRing[];
  face: 'icon' | 'temp';
}
export const gaugePrefs = (s: Partial<Settings>): GaugePrefs => ({ rings: s.features?.gauges ?? [], face: s.features?.gaugesFace ?? 'icon' });

type Modules = Pick<Settings['modules'], 'agents' | 'system' | 'noAi'>;
const isSystem = (id: GaugeId): id is SystemId => (SYSTEM_RINGS as readonly string[]).includes(id);
/** Ayrı gösterge kartının halkası; "Göstergeler" kartında null. */
export const ringOf = (id: GaugeWidget): GaugeId | null => (id === 'gauges' ? null : (id.slice('gauge-'.length) as GaugeId));

/** Göstergenin modülü kapalıysa nedeni; `short` dar yerde yazılır. */
export function shut(id: GaugeId, modules: Modules): { title: string; short: string } | null {
  if (isSystem(id)) return modules.system ? null : { title: 'Sistem modülü kapalı', short: 'Sistem kapalı' };
  if (modules.agents) return null;
  return { title: modules.noAi ? '“AI kullanmıyorum” açık' : 'AI Yöneticisi modülü kapalı', short: 'AI kapalı' };
}

export interface GaugeInput extends Omit<AiInput, 'prefs'> {
  prefs: GaugePrefs;
  rail: RailPrefs;
  load: WidgetLoad | null;
  modules: Modules;
}

const ai = (i: GaugeInput): AiInput => ({ prefs: { ...i.rail, ai: [] }, agents: i.agents, accounts: i.accounts, now: i.now });
/** Seçilebilecek halkalar, sırasıyla; ikinci hesap ancak bilinince vardır. */
const known = (i: GaugeInput) => ordered(i.prefs.rings, GAUGE_RINGS).filter(r => r.id !== 'claude2' || second(ai(i)));

/** Karttaki halkalar: seçilenlerden modülü açık olanlar; hiç kalmadıysa açık olanların ilki. Hepsi kapalıysa boş. */
export function shownGauges(i: GaugeInput): GaugeId[] {
  const open = known(i).filter(r => !shut(r.id, i.modules));
  const on = open.filter(r => r.on);
  return (on.length ? on : open.slice(0, 1)).map(r => r.id);
}

/** Kartta bir halka. */
export interface Gauge {
  id: GaugeId;
  name: string;
  color: string;
  label: string;
  /** Dolu payı (0–1); null: bilinmiyor. */
  fill: number | null;
  hot: boolean;
  /** "%34"; okunamadıysa "–", ölçüm gelmediyse boş. */
  value: string;
  /** Derece, varsa; `middle` onu gösteriyorsa kart ikinci kez yazmaz. */
  temp?: string;
  /** Yüzdenin yanındaki soluk yazı: derece, nedeni, bellek miktarı ya da kısa ad. */
  side: string;
  foot: string;
  /** Simge yerine ortada duran derece ya da bellek miktarı. */
  middle: Middle | null;
  /** AI halkası: ortadaki Zody'nin hâli ve rengi. */
  ai?: { state: AiState; tint: string };
}

export function gauge(id: GaugeId, i: GaugeInput): Gauge | null {
  if (isSystem(id)) {
    const row = systemRows({ ...i.rail, systemFace: i.prefs.face }, i.load).find(r => r.ring.id === id)!;
    const { ring, middle, short, temp, amount } = row;
    return { id, name: row.name, color: ring.color, label: ring.label, fill: ring.fill, hot: !!ring.hot, value: row.used, temp, side: (middle ? undefined : amount) ?? short, foot: ring.card.foot, middle };
  }
  const row = aiRows(ai(i)).find(r => r.ring.id === id);
  if (!row) return null;
  const { ring, state, tint } = row;
  return { id, name: row.name, color: ring.color, label: ring.label, fill: ring.fill, hot: false, value: ring.top, side: ring.fill === null ? row.short : '5 saat', foot: ring.card.foot, middle: null, ai: { state, tint } };
}

/** Düzenlerken kartta görünen seçenekler. Açık son halka kapatılamaz. */
export interface Choice {
  id: GaugeId;
  name: string;
  /** Kendi adı verilen hesabın altında "AI aracı" yazar. */
  sub?: string;
  color: string;
  on: boolean;
  why: ReturnType<typeof shut>;
}
export function choices(i: GaugeInput): Choice[] {
  const shown = shownGauges(i);
  return known(i).map(({ id }) => ({ id, ...look(id, i), on: shown.includes(id), why: shut(id, i.modules) }));
}
/** Seçenekteki nokta halkanın kendi rengindedir; ısınma ya da azalan limit onu değiştirmez. */
function look(id: GaugeId, i: GaugeInput): Pick<Choice, 'name' | 'sub' | 'color'> {
  if (isSystem(id)) {
    const { name, color } = gauge(id, { ...i, load: null })!;
    return { name, color };
  }
  const { short, tint } = aiRows(ai(i)).find(r => r.ring.id === id)!;
  return { name: short, sub: isCodex(id) || short === 'Claude' ? undefined : 'Claude', color: tint };
}

/** Halkayı açar ya da kapatır. Kapalı modülün ve bilinmeyen hesabın seçimi olduğu gibi kalır; kartta hiç halka
 *  kalmayacaksa null. */
export function toggled(id: GaugeId, i: GaugeInput): RailRing[] | null {
  const shown = shownGauges(i);
  if (shown.length === 1 && shown[0] === id) return null;
  const on = !shown.includes(id);
  // Hiç seçili yokken görünen ilk halka da seçilmiş sayılır.
  return ordered(i.prefs.rings, GAUGE_RINGS).map(r => ({ id: r.id, on: r.id === id ? on : r.on || shown.includes(r.id) }));
}

/** Bu widget'ların hangi verisi akmalı. Derece yalnız onu gösteren kart varken istenir. */
export function needs(ids: readonly WidgetId[], i: GaugeInput): { ai: boolean; system: boolean; temps: boolean } {
  const rings = ids.filter(isGaugeWidget).flatMap(w => {
    const one = ringOf(w);
    return one ? (shut(one, i.modules) ? [] : [one]) : shownGauges(i);
  });
  return { ai: rings.some(r => !isSystem(r)), system: rings.some(isSystem), temps: rings.some(r => r === 'cpu' || r === 'gpu') };
}

/** Ekleme listelerinde "Göstergeler" başlığı altındaki kısa adlar. */
export const GAUGE_NAMES: Record<GaugeWidget, string> = {
  gauges: 'Hepsi bir kartta', 'gauge-cpu': 'İşlemci', 'gauge-gpu': 'Ekran kartı', 'gauge-ram': 'Bellek', 'gauge-claude1': 'Claude', 'gauge-claude2': 'İkinci Claude', 'gauge-codex': 'Codex',
};

/** Ekleme listesi iki parçadır: ötekiler ve göstergeler. İkinci hesabın kartı ancak hesap bilinince eklenir (`two`). */
export function groups(ids: readonly WidgetId[], modules: Modules, two: boolean): { plain: WidgetId[]; gauges: { id: GaugeWidget; name: string; why?: string }[] } {
  return {
    plain: ids.filter(id => !isGaugeWidget(id)),
    gauges: ids.filter(isGaugeWidget).filter(id => two || id !== 'gauge-claude2').map(id => {
      const one = ringOf(id);
      const why = one ? shut(one, modules)?.title : !modules.system && !modules.agents ? shut('cpu', modules)!.title : undefined;
      return { id, name: GAUGE_NAMES[id], why };
    }),
  };
}
