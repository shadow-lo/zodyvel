// Dock tepsisi ve rozetleri (D6): saf yardımcılar (src-tauri/src/dock/tray.rs, badges.rs ile aynı şekiller).

export type TrayItem = { id: string; label: string; promoted: boolean; icon: string | null };
export type TrayList = { version: number; items: TrayItem[] | null };
export type Badges = { live: boolean; counts: Record<string, number> };

/** Görünür simgeler (Windows'ta görev çubuğunda tutulanlar) dock'ta, kalanlar "^" taşma menüsünde. */
export function splitTray(items: TrayItem[]): { shown: TrayItem[]; hidden: TrayItem[] } {
  return { shown: items.filter(i => i.promoted), hidden: items.filter(i => !i.promoted) };
}

/** Rozet yazısı: 1–9 sayı, 10 ve üstü "9+", yoksa null. */
export function badgeText(count: number | undefined): string | null {
  if (!count || count < 1 || !Number.isFinite(count)) return null;
  return count > 9 ? '9+' : String(Math.floor(count));
}

/** Taşma menüsü ölçüleri (eskiz: 3 sütun, 30 px hücre, 2 px aralık, 8 px iç boşluk, 1 px kenar). */
export const TRAY_COLS = 3;
const CELL = 30;
const GAP = 2;
const PAD = 8 + 1;

export function trayPopSize(count: number): { width: number; height: number } {
  const rows = Math.max(1, Math.ceil(count / TRAY_COLS));
  return {
    width: PAD * 2 + TRAY_COLS * CELL + (TRAY_COLS - 1) * GAP,
    height: PAD * 2 + rows * CELL + (rows - 1) * GAP,
  };
}

/** Yoklama aralığı (ms): tepsi listesi sık ama ucuz (değişmediyse liste gelmez); rozetler abonelik varsa seyrek. */
export const TRAY_POLL_MS = 4000;
export function badgePollMs(live: boolean): number {
  return live ? 60_000 : 15_000;
}
