// Oturumlar, Projeler ve İstemler dilimlerinin içeriği (Rust: src-tauri/src/cember/live.rs). Saf işlevler, testli.
import type { RingItem, RingStatus } from '../ring/types';

/** Listeden gelen öğe. `app`: kendi simgesi ayrıca istenir; `action`: Zodyvel'in kendi işlevi. */
export interface Item extends RingItem {
  app?: boolean;
  action?: string;
  items?: Item[] | null;
}

interface Head {
  note: string;
  status: RingStatus | null;
  badge: number | null;
}

/** Bir açılışın içeriği; `categories[].id` ilk halkadaki dilimin kimliği. */
export interface Live {
  turn: number;
  categories: (Head & { id: string; items: { id: string; name: string; note: string; icon: string; status: RingStatus | null }[] })[];
}

/** Menü açıkken değişen durumlar. */
export interface Change extends Head {
  turn: number;
  slices: string[];
  items: [id: string, status: RingStatus | null, note: string][];
}

/** İçini Zodyvel'in doldurduğu dilimler (src-tauri/src/cember/live.rs `fills`); ötekiler seçilince bir şey açar. */
const FILLED = new Set(['sessions', 'projects', 'prompts']);

/** Listeyi açılışın içeriğiyle birleştirir. İçeriği gelmemiş (ya da kapanışta bırakılmış) kategori boştur. */
export const fillLive = (items: readonly Item[], live: Live | null): Item[] =>
  items.map((it) => {
    if (!it.action || !FILLED.has(it.action)) return it;
    const got = live?.categories.find((c) => c.id === it.id);
    if (!got) return { ...it, items: [] };
    return { ...it, note: got.note, status: got.status, badge: got.badge, items: got.items.map((row) => ({ ...row, color: it.color })) };
  });

/** Durum noktalarını yeniler; öğe eklenmez, çıkmaz, yer değiştirmez. Başka açılışın değişikliği yok sayılır. */
export function applyChange(live: Live | null, change: Change): Live | null {
  if (live?.turn !== change.turn) return live;
  const now = new Map(change.items.map(([id, status, note]) => [id, { status, note }]));
  const { note, status, badge } = change;
  return {
    ...live,
    categories: live.categories.map((c) => (change.slices.includes(c.id) ? { ...c, note, status, badge, items: c.items.map((row) => ({ ...row, ...now.get(row.id) })) } : c)),
  };
}
