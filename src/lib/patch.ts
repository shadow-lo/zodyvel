// Ayar yaması: yalnız değişen alanlar Rust'a gider (`update_settings`). Rust yamayı kendi güncel ayarının
// üstüne uygular; iki pencere aynı anda yazsa da biri diğerinin alanını ezmez.
// Kural Rust'taki `merge_patch` ile aynı: nesneler alan alan, dizi ve tek değerler bütün olarak.

type Json = null | boolean | number | string | Json[] | { [key: string]: Json };

function isObject(v: unknown): v is Record<string, unknown> {
  return typeof v === 'object' && v !== null && !Array.isArray(v);
}

function same(a: unknown, b: unknown): boolean {
  if (a === b) return true;
  if (Array.isArray(a) && Array.isArray(b)) return a.length === b.length && a.every((x, i) => same(x, b[i]));
  if (isObject(a) && isObject(b)) {
    const ka = Object.keys(a);
    return ka.length === Object.keys(b).length && ka.every(k => k in b && same(a[k], b[k]));
  }
  return false;
}

/** `base`'den `next`'e geçmek için gereken en küçük yama; değişiklik yoksa `null`. Silinen alan yamaya
 *  girmez (Rust tarafında alan silinmez, varsayılana dönmesin). */
export function diffPatch(base: unknown, next: unknown): Record<string, Json> | null {
  if (!isObject(base) || !isObject(next)) return null;
  const out: Record<string, Json> = {};
  for (const [key, value] of Object.entries(next)) {
    const before = base[key];
    if (same(before, value)) continue;
    if (isObject(before) && isObject(value)) {
      const inner = diffPatch(before, value);
      if (inner) out[key] = inner;
    } else {
      out[key] = (value === undefined ? null : value) as Json;
    }
  }
  return Object.keys(out).length ? out : null;
}
