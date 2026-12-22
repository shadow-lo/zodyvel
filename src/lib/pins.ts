// Sabitler (dock D2): dock, Sekmeler temasının Sabitler sekmesi ve üst çubuk şeridi AYNI listeyi kullanır
// (`Settings.apps`, Rust apps.rs, en çok MAX_APPS = 12). Burada yalnız saf yardımcılar var (store içe alınmaz:
// dock penceresinin izinleri dar kalsın). Kaydetmek için ada/ayarlar `saveSettings`, dock `dock_move` kullanır.

export const MAX_PINS = 12;

/** `from` sırasındaki öğeyi `to` sırasına taşır (sınır içinde); yeni dizi döner. Rust tasks::move_to ile aynı. */
export function moveTo<T>(list: readonly T[], from: number, to: number): T[] {
  const out = [...list];
  if (from < 0 || from >= out.length) return out;
  const [item] = out.splice(from, 1);
  out.splice(Math.max(0, Math.min(to, out.length)), 0, item as T);
  return out;
}

/**
 * Sürüklenen düğmenin bırakılacağı sıra: imlecin x'i, diğer düğmelerin orta noktalarıyla karşılaştırılır.
 * `centers` sürüklenen dahil bütün sabitlerin (sırayla) orta noktaları.
 */
export function dropIndex(centers: readonly number[], from: number, x: number): number {
  let to = 0;
  centers.forEach((c, i) => {
    if (i !== from && x > c) to++;
  });
  return to;
}

/** Simgesi yoksa harf: adın ilk harfi (Türkçe büyük harf). */
export function pinLetter(name: string): string {
  return (name.trim()[0] ?? '?').toLocaleUpperCase('tr');
}
