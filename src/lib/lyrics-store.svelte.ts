// Çalan şarkının sözleri, ortak tek kopya: Müzik ekranı (hangi sekmeyle açılacağı) ve Sözler paneli aynı
// isteği paylaşır; şarkı başına tek `music_lyrics` çağrısı (Rust ayrıca bellekte önbellekler). Yalnız
// `features.lyrics` açıkken çağrılır; kapalıyken ağa çıkılmaz.
import { callOrThrow, inTauri } from './ipc';
import { demoLyrics, trackKey, type Lyrics } from './lyrics';
import type { NowPlaying } from './types';

export const lyricsNow = $state({
  key: null as string | null,
  lyrics: null as Lyrics | null,
  failed: false,
});

/** Şarkı değiştiyse sözleri ister; aynı şarkıda hiçbir şey yapmaz. Geç gelen eski yanıt yok sayılır. */
export function ensureLyrics(music: NowPlaying, force = false): void {
  const k = trackKey(music);
  if (!force && k === lyricsNow.key) return;
  lyricsNow.key = k;
  lyricsNow.lyrics = null;
  lyricsNow.failed = false;
  if (!inTauri) {
    lyricsNow.lyrics = demoLyrics(music.durationMs);
    return;
  }
  callOrThrow<Lyrics>('music_lyrics', { title: music.title, artist: music.artist, durationMs: music.durationMs })
    .then(l => {
      if (lyricsNow.key === k) lyricsNow.lyrics = l;
    })
    .catch(() => {
      if (lyricsNow.key === k) lyricsNow.failed = true;
    });
}

/** Özellik kapanınca: eldeki sözler bırakılır. */
export function dropLyrics(): void {
  lyricsNow.key = null;
  lyricsNow.lyrics = null;
  lyricsNow.failed = false;
}

/** Bu şarkının okunacak sözü var mı (senkron ya da düz). Enstrümantal, bulunamadı ya da henüz yok: false. */
export function hasLyrics(music: NowPlaying | null): boolean {
  if (!music?.title || lyricsNow.key !== trackKey(music)) return false;
  const l = lyricsNow.lyrics;
  return !!l && ((l.kind === 'synced' && l.lines.length > 0) || (l.kind === 'plain' && l.plain.trim() !== ''));
}
