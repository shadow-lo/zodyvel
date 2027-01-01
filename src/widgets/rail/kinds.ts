// Çentikteki rayın türleri ve ayarları (Rust `widgets/kind.rs`, `widgets/rings.rs`). Saf, testli.
import { widgetModules } from '../../lib/parts';
import type { DrawerKind, Features, RailRing, Settings } from '../../lib/types';

export type RailKind = Exclude<DrawerKind, 'widgets'>;

/** Çentikte açılabilecekler (dişli paneli ve Ayarlar). */
export const OPENS: readonly { id: DrawerKind; name: string }[] = [
  { id: 'widgets', name: "Widget'lar" },
  { id: 'ai', name: 'AI' },
  { id: 'system', name: 'Bilgisayar' },
];

/** Halkaların ortasında durabilecekler (dişli paneli ve Ayarlar). Logo yalnız logolu derlemede sorulur (`__LOGO__`). */
export const AI_FACES: readonly (readonly [id: Features['railFace'], name: string])[] = [['zody', 'Zody'], ['logo', 'Logo']];
export const SYSTEM_FACES: readonly (readonly [id: Features['railSystemFace'], name: string])[] = [['icon', 'Simge'], ['temp', 'Derece']];

type Modules = Pick<Settings['modules'], 'agents' | 'system' | 'noAi'>;
/** Görünümün verisini aldığı modül açık mı (Rust `Kind::available`). */
export const usable = (kind: DrawerKind, modules: Pick<Modules, 'agents' | 'system'>): boolean => (kind === 'ai' ? modules.agents : kind === 'system' ? modules.system : true);
/** Seçilemeyen görünümler: nedeni ve Ayarlar'da onu açan satırın adı. */
export const closed = (modules: Modules): { id: DrawerKind; name: string; why: string; row: string }[] =>
  OPENS.filter(o => !usable(o.id, modules)).map(o => ({
    ...o,
    ...(o.id === 'system' ? { why: 'modülü kapalı.', row: 'İşlemci, ekran kartı ve bellek' } : modules.noAi ? { why: 'Yapay zekâ kapalı.', row: 'Yapay zekâ kullan' } : { why: 'AI Yöneticisi modülü kapalı.', row: 'Oturumları adada göster' }),
  }));
/** Çentiğin şimdi açacağı görünüm (Rust `Kind::of`): seçilenin modülü kapalıysa widget paneli. */
export const opens = (s: Settings): DrawerKind => (usable(s.features.drawerKind, widgetModules(s)) ? s.features.drawerKind : 'widgets');

/** Dişli panelinin altındaki açıklama: ne kapalı, Ayarlar'ın hangi sayfasından açılır. */
export interface RailNote {
  name?: string;
  text: string;
  link: string;
  page: 'ai' | 'pc' | 'limit';
}
export function railNotes(kind: RailKind, modules: Modules, limits: boolean): RailNote[] {
  const off = closed(modules).map(({ id, name, why }): RailNote => (id === 'system' ? { name, text: why, link: 'Bilgisayar', page: 'pc' } : { name, text: why, link: 'Yapay zekâ', page: 'ai' }));
  return kind === 'ai' && !limits ? [{ text: 'Claude limit kartları kapalı.', link: 'Limit ve kullanım', page: 'limit' }, ...off] : off;
}

/** Bir halka ve kartı. */
export interface RingView {
  id: string;
  color: string;
  /** Ekran okuyucuya: "İşlemci: yüzde 34, 62 derece". */
  label: string;
  /** Dolu payı (0–1); null: bilinmiyor, yalnız gri halka. */
  fill: number | null;
  /** Halkanın altındaki iki satır; ikincisi yoksa yeri boş kalır. */
  top: string;
  below?: string;
  /** Fazla ısındı: halka ve derece kırmızı. */
  hot?: boolean;
  card: {
    title: string;
    /** Onay bekliyor: başlık sarı. */
    wait?: boolean;
    values: { text: string; unit?: string; low?: boolean }[];
    foot: string;
  };
}

/** Dişli panelinde bir satır; kapalı olanlar da burada. */
export interface RowView {
  ring: RingView;
  name: string;
  note: string;
  on: boolean;
}

/** Dişli panelindeki değişiklik (Rust `rings::Change`). */
export interface RailChange {
  rings?: RailRing[];
  /** Halkaların ortası. */
  face?: string;
  open?: DrawerKind;
}

/** Rayın baktığı ayarlar. */
export interface RailPrefs {
  ai: RailRing[];
  aiFace: Features['railFace'];
  system: RailRing[];
  systemFace: Features['railSystemFace'];
  /** AI aracı limit kartları açık mı; kapalıyken yüzde yok. */
  limits: boolean;
  /** AI aracı hesaplarının Ayarlar'daki adları; ikincinin klasörü seçildi mi. */
  names: [string, string];
  second: boolean;
}

export function railPrefs(s: Partial<Settings>): RailPrefs {
  const f = s.features;
  return {
    ai: f?.railAi ?? [],
    aiFace: f?.railFace ?? 'zody',
    system: f?.railSystem ?? [],
    systemFace: f?.railSystemFace ?? 'icon',
    limits: f?.planLimit ?? false,
    names: [s.limits?.first ?? '', s.limits?.second ?? ''],
    second: !!s.limits?.secondDir,
  };
}

/** Değişiklik uygulanmış ayarlar: Rust'tan dönene kadar ekranda bu durur. */
export function changed(p: RailPrefs, kind: RailKind, { rings, face }: RailChange): RailPrefs {
  return kind === 'ai'
    ? { ...p, ai: rings ?? p.ai, aiFace: (face as RailPrefs['aiFace']) ?? p.aiFace }
    : { ...p, system: rings ?? p.system, systemFace: (face as RailPrefs['systemFace']) ?? p.systemFace };
}

/** Listenin bilinen halkaları, kendi sırasıyla; ayarda olmayan sona açık eklenir. */
export function ordered<T extends string>(list: readonly RailRing[], known: readonly T[]): { id: T; on: boolean }[] {
  const seen = list.filter((r, i): r is { id: T; on: boolean } => known.includes(r.id as T) && list.findIndex(o => o.id === r.id) === i);
  return [...seen, ...known.filter(id => !seen.some(r => r.id === id)).map(id => ({ id, on: true }))];
}

/** Panelin gösterdiği satırların yeni sırası; panelde olmayanlar (bilinmeyen ikinci hesap) sonda kalır. */
export const withHidden = (shown: readonly RailRing[], all: readonly RailRing[]): RailRing[] => [...shown, ...all.filter(r => !shown.some(s => s.id === r.id))];

/** Raya çizilenler: açık satırlar; hepsi kapalıysa ilki (boş ray olmaz). */
export function shownRings(rows: readonly RowView[]): RingView[] {
  const on = rows.filter(r => r.on);
  return (on.length ? on : rows.slice(0, 1)).map(r => r.ring);
}
