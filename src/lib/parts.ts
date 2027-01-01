// Bir modülün iki yüzü: adadaki sekmesi ve widget'ı (çekmece, masaüstü, Dock, Başlat, Çember). İkisi ayrı açılıp
// kapanır; Rust'taki eşi src-tauri/src/parts.rs. Saf (tests/parts.test.ts).
import { metersOn, todosOn, type Settings } from './types';

export const PARTS = ['todos', 'meters', 'music', 'system', 'agenda', 'agents', 'water', 'weather', 'github', 'usage'] as const;
export type Part = (typeof PARTS)[number];
export const isPart = (id: string): id is Part => (PARTS as readonly string[]).includes(id);

type From = Pick<Settings, 'modules' | 'features'>;

/** Modül adada açık mı. */
export function partOn({ modules: m, features: f }: From, id: Part): boolean {
  switch (id) {
    case 'todos':
      return todosOn(m);
    case 'meters':
      return metersOn(m);
    case 'water':
      return f.water;
    case 'weather':
      return f.widgetWeather;
    case 'github':
      return f.sources && f.sourceGithub;
    case 'usage':
      return f.usage;
    default:
      return m[id];
  }
}

/** Widget'ın kendi anahtarı; "AI kullanmıyorum" hesaba katılmadan. Eski ayarda yoksa modülün hâli. */
export const widgetFlag = (s: From, id: Part): boolean => s.modules[`${id}Widget`] ?? partOn(s, id);

/** Modülün widget'ı kullanılabilir mi. "AI kullanmıyorum" açıkken AI widget'ları kapalıdır. */
export const widgetOn = (s: From, id: Part): boolean => widgetFlag(s, id) && !(s.modules.noAi && (id === 'agents' || id === 'usage'));

/** Çentikteki rayın ve göstergelerin baktığı modüller. */
export const widgetModules = (s: From) => ({ agents: widgetOn(s, 'agents'), system: widgetOn(s, 'system'), noAi: s.modules.noAi ?? false });

/** Widget'tan açılan ada sekmeleri; kapalı modülün sekmesi yoktur (Rust `widgets::open_on_island`). */
export type PartTab = 'ai' | 'music' | 'todos' | 'agenda' | 'meters' | 'pc' | 'github';
const TAB: Record<PartTab, Part> = { ai: 'agents', music: 'music', todos: 'todos', agenda: 'agenda', meters: 'meters', pc: 'system', github: 'github' };
export const NO_CLOSED: ReadonlySet<string> = new Set();
/** Adada kapalı sekmeler. */
export const closedTabs = (s: From): ReadonlySet<string> => new Set((Object.keys(TAB) as PartTab[]).filter(t => !partOn(s, TAB[t])));

/** Widget'ı aç/kapat; adadaki anahtar değişmez. */
export const setWidget = (s: From, id: Part, on: boolean): void => void (s.modules[`${id}Widget`] = on);
