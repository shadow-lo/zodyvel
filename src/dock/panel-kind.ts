// Karonun kendi paneli: tür adları, görünüm seçeneği ve "tıklayınca" kararı. Saf, testli (tests/dock-panel.test.ts).
// Tür adı Rust `dock::TILE_PANEL` ile aynı: takvim (saat) ve karo ayarı panelleriyle karışmasın diye önekli.
import { TILE_IDS, type TileId, type TileLook } from './tiles';

/** Ayarlar › Dock › Widget panelleri: dolgulu (varsayılan) ya da kartlı (Rust `PANEL_LOOKS`). */
export const PANEL_LOOKS = ['filled', 'cards'] as const;
export type PanelLook = (typeof PANEL_LOOKS)[number];
export const panelLookOf = (value: unknown): PanelLook => PANEL_LOOKS.find(l => l === value) ?? PANEL_LOOKS[0];

export const panelKind = (id: TileId): string => `w-${id}`;
/** Açılan panel bir karonunkiyse karosu. */
export const panelTile = (kind: string): TileId | null => TILE_IDS.find(id => panelKind(id) === kind) ?? null;

/** Panelin altındaki "Adada aç"ın sekmesi. */
export const TABS = { ai: 'ai', music: 'music', weather: 'today', water: 'today', system: 'pc', todos: 'todos', timer: 'meters', github: 'zody', calendar: 'agenda' } as const satisfies Record<TileId, string>;

export type Press = 'panel' | 'session' | 'toggle' | 'taskmgr' | 'todo' | 'timer' | 'calendar' | 'drink';
const OWN: Partial<Record<TileId, Press>> = { ai: 'session', music: 'toggle', system: 'taskmgr', todos: 'todo', timer: 'timer', calendar: 'calendar', water: 'drink' };
/** Karoya basınca: kendi paneli; "Tıklayınca" ayarında widget'ın işi seçiliyse o. Çalan yokken oynatılamaz, panel açılır. */
export function pressOf(id: TileId, look: Pick<TileLook, 'act'>, canToggle: boolean): Press {
  const own = look.act ? OWN[id] : undefined;
  return !own || (own === 'toggle' && !canToggle) ? 'panel' : own;
}
