// Senkron şarkı sözleri (L1): Rust `lyrics.rs` sözleri LRCLIB'den getirir; burada yalnız saf kararlar var
// (o anki satır, sonraki satıra kalan süre, şarkı anahtarı). Arayüz zamanlayıcıyı yalnız çalarken ve
// bir sonraki satırın başına kurar; saniyede bir yoklama yok.
import type { NowPlaying } from './types';

export interface LyricLine {
  /** Satırın başladığı an (parçanın başından, ms). */
  atMs: number;
  text: string;
}

export interface Lyrics {
  kind: 'synced' | 'plain' | 'instrumental' | 'none';
  lines: LyricLine[];
  plain: string;
}

/** O anki satır (ikili arama): `ms`'ten önce başlayan son satır; ilk satırdan önce -1. */
export function lineAt(lines: readonly LyricLine[], ms: number): number {
  let lo = 0;
  let hi = lines.length;
  while (lo < hi) {
    const mid = (lo + hi) >> 1;
    if ((lines[mid]?.atMs ?? 0) <= ms) lo = mid + 1;
    else hi = mid;
  }
  return lo - 1;
}

/** Bir sonraki satıra kalan süre (ms); son satırdaysa null. */
export function msUntilNext(lines: readonly LyricLine[], ms: number): number | null {
  const next = lines[lineAt(lines, ms) + 1];
  return next ? Math.max(0, next.atMs - ms) : null;
}

/** Çalarken konum son ölçümden ileri sayılır (MusicCard ile aynı tahmin); süreyi aşmaz. */
export function positionAt(music: NowPlaying, now: number): number {
  const ahead = music.playing ? Math.max(0, now - music.updatedAt) : 0;
  const pos = music.positionMs + ahead;
  return music.durationMs > 0 ? Math.min(music.durationMs, pos) : pos;
}

/** Aynı şarkı için tek istek: sanatçı + başlık + saniye cinsinden süre. */
export function trackKey(music: Pick<NowPlaying, 'title' | 'artist' | 'durationMs'>): string {
  return `${music.artist.trim().toLowerCase()}\u0000${music.title.trim().toLowerCase()}\u0000${Math.floor(music.durationMs / 1000)}`;
}

/** Düz sözleri satırlara böler (boş satırlar kıta arası olarak tek boşluğa iner). */
export function plainLines(plain: string): string[] {
  const out: string[] = [];
  for (const raw of plain.split(/\r?\n/)) {
    const line = raw.trim();
    if (line || (out.length && out[out.length - 1] !== '')) out.push(line);
  }
  while (out.length && out[out.length - 1] === '') out.pop();
  return out;
}

/** Tarayıcı önizlemesi (Tauri yok) için örnek sözler: demo şarkıda akışı gösterir. */
export function demoLyrics(durationMs: number): Lyrics {
  const words = ['şehrin ışıkları sönerken', 'adımlarım sessiz kalır', 'yol uzar, gece yanımda', 'bir şarkı daha çalar', 've sabah gelmez sanki', ''];
  const step = Math.max(3000, Math.floor((durationMs || 180_000) / 24));
  const lines = Array.from({ length: 24 }, (_, i) => ({ atMs: i * step, text: words[i % words.length] ?? '' }));
  return { kind: 'synced', lines, plain: '' };
}
