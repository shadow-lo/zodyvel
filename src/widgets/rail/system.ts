// Bilgisayar görünümünün halkaları: işlemci, ekran kartı, bellek. Rust'ın veremediği değer hiç gelmez (`WidgetLoad`);
// derece yoksa yerine nedeni yazılır, "0°" ya da "--" gösterilmez. Saf, testli.
import { fixed } from '../../lib/format';
import type { NoTemp, WidgetLoad } from '../model';
import { ordered, type RailPrefs, type RingView, type RowView } from './kinds';
import type { Cell } from './layout';

/** Rust `rings.rs` `SYSTEM` ile aynı. */
export const SYSTEM_RINGS = ['cpu', 'gpu', 'ram'] as const;
export type SystemId = (typeof SYSTEM_RINGS)[number];

const LOOK: Record<SystemId, { name: string; short: string; color: string }> = {
  cpu: { name: 'İşlemci', short: 'CPU', color: '#6fe3cf' },
  gpu: { name: 'Ekran kartı', short: 'GPU', color: '#b39bff' },
  ram: { name: 'Bellek', short: 'RAM', color: '#6ea8ff' },
};
/** İki satırlı hücre: yüzde ve derece. */
export const SYSTEM_CELL: Cell = { h: 88, top: 4.5, gap: 3 };

/** Halkanın ortasında ne var: simge, derece ya da bellek miktarı (GB). */
export interface Middle {
  text: string;
  unit?: string;
}
export interface SystemRow extends RowView {
  middle: Middle | null;
  /** Gösterge widget'ları için ham parçalar: kısa ad, "%34" ("–": okunamadı, "": ölçüm gelmedi), "62°" ve derecenin
   *  yerine durabilecek yazı ("aranıyor", "7 GB"). */
  short: string;
  used: string;
  temp?: string;
  amount?: string;
}

const share = (n: number) => Math.min(100, Math.max(0, Math.round(n)));

/** "AMD Ryzen 5 6600H with Radeon Graphics" → "Ryzen 5 6600H", "12th Gen Intel(R) Core(TM) i7-12700H" → "Core i7-12700H". */
export function cpuLabel(raw: string): string {
  return raw
    .replace(/\((R|TM|C)\)/gi, '')
    .replace(/\s+(with|w\/)\s.*$/i, '')
    .replace(/\s*@.*$/, '')
    .replace(/^\d+th Gen\s+/i, '')
    .replace(/\b(AMD|Intel|CPU|Processor|\w+-Core)\b/gi, '')
    .replace(/\s+/g, ' ')
    .trim();
}

/** "NVIDIA GeForce RTX 3050 Ti Laptop GPU" → "RTX 3050 Ti", "AMD Radeon(TM) Graphics" → "Radeon Graphics". */
export function gpuLabel(raw: string): string {
  return raw
    .replace(/\((R|TM|C)\)/gi, '')
    .replace(/\b(NVIDIA|GeForce|AMD|Intel|Laptop|GPU)\b/gi, '')
    .replace(/\s+/g, ' ')
    .trim();
}

/** Derece yokken: halkanın altına yazılan (yalnız geçici durumlar) ve nedeni anlatan cümle. */
interface Reason {
  short?: string;
  text: string;
}
const NO_TEMP: Record<'cpu' | 'gpu', Partial<Record<NoTemp, Reason>>> = {
  cpu: { searching: { short: 'aranıyor', text: 'Sıcaklık sensörü aranıyor' }, missing: { text: 'Bilgisayar sıcaklık vermiyor' }, lost: { text: "HWiNFO'dan sıcaklık gelmiyor" } },
  gpu: { asleep: { short: 'uyuyor', text: 'Kart uyurken sıcaklık okunmaz' }, missing: { text: 'Kart sıcaklık vermiyor' } },
};

interface Reading {
  /** Kullanım ya da doluluk (0–100); null: okunamadı. */
  pct: number | null;
  temp?: number;
  hot?: boolean;
  /** Derece yoksa nedeni. */
  why?: Reason;
  /** Bellek: "7". */
  gb?: string;
  foot: string;
}

/** Rayda gösterilen ekran kartı: Rust seçer (`rail`); ayrı kart varsa odur. */
const cardOf = (load: WidgetLoad) => load.gpus?.find(g => g.rail) ?? load.gpus?.[0];

function read(id: SystemId, load: WidgetLoad | null): Reading {
  if (!load) return { pct: null, foot: '' };
  if (id === 'cpu') return { pct: share(load.cpu), temp: load.cpuTemp, hot: load.cpuHot, why: load.cpuNoTemp && NO_TEMP.cpu[load.cpuNoTemp], foot: cpuLabel(load.cpuName ?? '') };
  if (id === 'ram') {
    if (!(load.ramTotalGb > 0)) return { pct: null, foot: '' };
    const gb = fixed(load.ramUsedGb, 0);
    return { pct: share((load.ramUsedGb / load.ramTotalGb) * 100), gb, foot: `${gb} / ${fixed(load.ramTotalGb, 0)} GB` };
  }
  const card = cardOf(load);
  if (!card) return { pct: null, foot: '' };
  const memory = card.vramTotalGb > 0 ? `${fixed(card.vramUsedGb, 1)} / ${fixed(card.vramTotalGb, 0)} GB` : '';
  return { pct: share(card.util), temp: card.temp, hot: card.hot, why: card.noTemp && NO_TEMP.gpu[card.noTemp], foot: [gpuLabel(card.name), memory].filter(Boolean).join(' · ') };
}

/** Dişli panelindeki satırın notu. */
function noteOf(id: SystemId, r: Reading, ready: boolean): string {
  if (id === 'ram') return 'Doluluk';
  if (ready && r.pct === null) return 'Bu bilgisayarda bulunamadı';
  return r.why ? `Kullanım. ${r.why.text}` : 'Kullanım ve sıcaklık';
}

export function systemRows(prefs: RailPrefs, load: WidgetLoad | null): SystemRow[] {
  const byTemp = prefs.systemFace === 'temp';
  return ordered(prefs.system, SYSTEM_RINGS).map(({ id, on }) => {
    const { name, short, color } = LOOK[id];
    const r = read(id, load);
    const temp = r.temp === undefined ? undefined : `${Math.round(r.temp)}°`;
    const hot = !!r.hot && temp !== undefined;
    // Ölçüm daha gelmedi (ray yeni açıldı): yazı yok, halka boş. Geldi ama değer yoksa "–".
    const pct = r.pct !== null ? `%${r.pct}` : load ? '–' : '';
    const amount = temp ?? r.why?.short ?? (r.gb === undefined ? undefined : `${r.gb} GB`);
    const values: RingView['card']['values'] = [{ text: pct || '–', unit: r.pct === null ? (load ? 'Okunamadı' : 'Ölçülüyor') : id === 'ram' ? 'dolu' : 'kullanım' }];
    if (temp !== undefined) values.push({ text: temp, low: hot });
    return {
      name,
      note: noteOf(id, r, load !== null),
      on,
      short,
      used: pct,
      temp,
      amount,
      middle: !byTemp ? null : temp !== undefined ? { text: temp } : r.gb !== undefined ? { text: r.gb, unit: 'GB' } : null,
      ring: {
        id,
        color: hot ? 'var(--red)' : color,
        label: [`${name}: ${r.pct === null ? 'okunamadı' : `yüzde ${r.pct}`}`, temp !== undefined && `${Math.round(r.temp!)} derece`, r.why?.text, hot && 'fazla ısındı'].filter(Boolean).join(', '),
        fill: r.pct === null ? null : r.pct / 100,
        top: byTemp ? short : pct,
        below: byTemp ? pct : amount,
        hot,
        card: { title: name, values, foot: hot ? 'Fazla ısındı' : (r.why?.text ?? r.foot) },
      },
    };
  });
}
