// Site izleme (Faz 5 F3, Rust sites.rs): ayar sayfasındaki adres girişi ve "düştü" bildirimi. Yoklamayı
// yalnız Rust yapar (özellik açıkken, 5 dk'da bir HEAD); burada saf yardımcılar var.

import type { Toast } from './notice';

export const MAX_SITES = 5;
const MAX_URL = 200;
/** Site düşünce renk alanı bu kadar kırmızı kalır (yalnız opacity geçişi). */
export const SITE_RED_MS = 6000;

export interface SiteStatus {
  url: string;
  up: boolean | null;
  code: number | null;
  ms: number | null;
  checkedAt: number | null;
}

export interface SiteDown {
  url: string;
  host: string;
  reason: string;
  at: number;
}

/** Yazılan adres: şema yoksa https:// eklenir. Geçersizse null (Rust `sites::clean` ile aynı kurallar). */
export function normalizeUrl(input: string): string | null {
  let url = input.trim();
  if (!url) return null;
  if (!/^https?:\/\//i.test(url)) {
    if (/^[a-z][a-z0-9+.-]*:/i.test(url) && !/^[^/]+:\d/.test(url)) return null;
    url = `https://${url}`;
  }
  if (Array.from(url).length > MAX_URL || /[\s\p{Cc}]/u.test(url)) return null;
  const host = url.replace(/^https?:\/\//i, '').split(/[/?#]/)[0] ?? '';
  return host ? url : null;
}

/** Listeye ekleme: geçersiz, tekrar ya da sınır doluysa nedeni döner. */
export function addUrl(urls: readonly string[], input: string): { urls: string[] } | { error: string } {
  const url = normalizeUrl(input);
  if (!url) return { error: 'Geçerli bir adres yaz (https://…).' };
  if (urls.some(u => u.toLowerCase() === url.toLowerCase())) return { error: 'Bu adres zaten listede.' };
  if (urls.length >= MAX_SITES) return { error: `En çok ${MAX_SITES} adres izlenir.` };
  return { urls: [...urls, url] };
}

/** "son: 200 · 142 ms" ya da "yanıt yok" / "henüz bakılmadı". */
export function statusText(s: SiteStatus | undefined): string {
  if (!s || s.up === null) return 'henüz bakılmadı';
  if (s.code === null) return 'son: yanıt yok';
  return `son: ${s.code}${s.ms !== null ? ` · ${s.ms} ms` : ''}`;
}

/** Düştü bildirimi (kısa not; renk alanı ayrıca SITE_RED_MS kırmızı). */
export function siteNote(down: SiteDown): Toast {
  return { key: `site:${down.url}:${down.at}`, mood: 'error', title: `${down.host} yanıt vermiyor`, detail: `Site · ${down.reason}`, tab: 'pc' };
}
