import { describe, expect, it } from 'vitest';
import { demoLyrics, lineAt, msUntilNext, plainLines, positionAt, trackKey } from '../src/lib/lyrics';
import type { NowPlaying } from '../src/lib/types';

const lines = [
  { atMs: 5_000, text: 'a' },
  { atMs: 10_000, text: 'b' },
  { atMs: 15_000, text: 'c' },
];

const song = (over: Partial<NowPlaying> = {}): NowPlaying => ({
  title: 'Gece',
  artist: 'Biri',
  app: 'Spotify',
  playing: true,
  positionMs: 10_000,
  durationMs: 200_000,
  updatedAt: 1_000_000,
  artId: null,
  canToggle: true,
  canNext: true,
  canPrev: true,
  canSeek: true,
  demo: false,
  ...over,
});

describe('şarkı sözleri', () => {
  it('o anki satır ikili aramayla bulunur', () => {
    expect(lineAt(lines, 0)).toBe(-1);
    expect(lineAt(lines, 4_999)).toBe(-1);
    expect(lineAt(lines, 5_000)).toBe(0);
    expect(lineAt(lines, 12_000)).toBe(1);
    expect(lineAt(lines, 99_000)).toBe(2);
    expect(lineAt([], 1_000)).toBe(-1);
  });

  it('bir sonraki satıra kalan süre', () => {
    expect(msUntilNext(lines, 0)).toBe(5_000);
    expect(msUntilNext(lines, 12_000)).toBe(3_000);
    expect(msUntilNext(lines, 15_000)).toBeNull();
  });

  it('konum çalarken ileri sayılır, dururken sabit', () => {
    expect(positionAt(song(), 1_002_500)).toBe(12_500);
    expect(positionAt(song({ playing: false }), 1_002_500)).toBe(10_000);
    expect(positionAt(song({ positionMs: 199_000 }), 1_010_000)).toBe(200_000);
    expect(positionAt(song(), 999_000)).toBe(10_000);
  });

  it('şarkı anahtarı küçük farklarda değişmez', () => {
    expect(trackKey(song())).toBe(trackKey(song({ title: ' gece ', durationMs: 200_900 })));
    expect(trackKey(song())).not.toBe(trackKey(song({ title: 'Sabah' })));
  });

  it('düz sözler kıtalara bölünür', () => {
    expect(plainLines('a\r\nb\n\n\n c \n\n')).toEqual(['a', 'b', '', 'c']);
    expect(plainLines('')).toEqual([]);
  });

  it('önizleme sözleri sıralı', () => {
    const demo = demoLyrics(240_000);
    expect(demo.kind).toBe('synced');
    expect(demo.lines.every((l, i) => i === 0 || l.atMs > (demo.lines[i - 1]?.atMs ?? -1))).toBe(true);
  });
});
