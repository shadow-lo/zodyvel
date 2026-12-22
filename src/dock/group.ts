// Dock sürükle-sırala grupları (saf, testli): sabitler kendi aralarında (sıra ayara yazılır), sabitlenmemiş açık
// uygulamalar kendi aralarında (sıra Rust winwatch'ta tutulur). Bir grup diğerine taşınamaz.

export type GroupItem = { key: string; pinId: string | null };

/** Sürüklenen düğmenin grubu (sırayla) ve gruptaki yeri; düğme yoksa null. */
export function dragGroup<T extends GroupItem>(items: readonly T[], key: string): { group: T[]; from: number } | null {
  const item = items.find(i => i.key === key);
  if (!item) return null;
  const pinned = item.pinId !== null;
  const group = items.filter(i => (i.pinId !== null) === pinned);
  return { group, from: group.findIndex(i => i.key === key) };
}

/** Sürüklenen düğmenin düşeceği sıra: düğmeler eşit aralıklı (`pitch`), `dx` farenin aldığı yol. */
export function dragTo(from: number, dx: number, pitch: number, count: number): number {
  return Math.max(0, Math.min(count - 1, from + Math.round(dx / pitch)));
}

/** Sürükleme sürerken `i` sırasındaki düğmenin kaç yer kayacağı (sürüklenenin kendisi hedef yerine). */
export function makeRoom(i: number, from: number, to: number): number {
  if (i === from) return to - from;
  if (i > from && i <= to) return -1;
  return i < from && i >= to ? 1 : 0;
}

/** Bütün listede grubu yeni sırasına koyar; grup dışındakiler yerinde kalır. */
export function moveInGroup<T extends GroupItem>(items: readonly T[], key: string, to: number): T[] {
  const g = dragGroup(items, key);
  if (!g) return [...items];
  const next = [...g.group];
  next.splice(to, 0, ...next.splice(g.from, 1));
  return items.map(i => (g.group.includes(i) ? next.shift()! : i));
}
