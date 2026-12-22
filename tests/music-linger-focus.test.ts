import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { musicLingers, MUSIC_LINGER_MS, notchView } from '../src/lib/live';
import { eqLive } from '../src/lib/motion';
import { defaultSettings, type NowPlaying } from '../src/lib/types';

const song = (playing: boolean): NowPlaying => ({
  title: 'Çok Güzel Hareketler 2',
  artist: 'ÇGH',
  app: 'Chrome',
  playing,
  positionMs: 0,
  durationMs: 1000,
  updatedAt: 0,
  artId: null,
  canToggle: true,
  canNext: false,
  canPrev: false,
  canSeek: false,
  demo: false,
});

describe('duraklatılan müzik bir süre çentikte kalır (17.12.2026)', () => {
  it('duraklatıldıktan sonra MUSIC_LINGER_MS boyunca kalır, sonra kalkar', () => {
    const t = 1_000_000;
    expect(musicLingers(song(false), t, t + 1000)).toBe(true);
    expect(musicLingers(song(false), t, t + MUSIC_LINGER_MS + 1)).toBe(false);
    expect(musicLingers(song(false), 0, t)).toBe(false);
    expect(musicLingers(song(true), t, t + 1000)).toBe(false);
  });

  it('notchView duraklatılmış müziği hap olarak tutar', () => {
    const prefs = { ...defaultSettings.notch, live: true, music: true };
    const base = { notice: null, prefs, agents: [], meters: [], mode: null, music: song(false), now: 2000 };
    expect(notchView({ ...base, pausedAt: 1000 }).lead?.kind).toBe('music');
    expect(notchView({ ...base, pausedAt: 0 }).lead).toBeNull();
  });
});

describe('ses çubukları', () => {
  it('anahtar açık ve Hareket Kapalı değilse oynar; eski dosyada anahtar yoksa açık', () => {
    expect(eqLive({}, 'full')).toBe(true);
    expect(eqLive({ eqAnim: true }, 'less')).toBe(true);
    expect(eqLive({ eqAnim: false }, 'full')).toBe(false);
    expect(eqLive({ eqAnim: true }, 'off')).toBe(false);
    expect(defaultSettings.island.eqAnim).toBe(true);
  });
});

describe('kaynağa geçiş', () => {
  it('mini alanda kaynak düğmesi, müzik kartında kapak ve başlık tıklanır', () => {
    expect(readFileSync('src/island/parts/NotchMini.svelte', 'utf8')).toContain("onaction({ op: 'musicFocus' })");
    const card = readFileSync('src/island/parts/MusicCard.svelte', 'utf8');
    expect(card).toContain('<button class="art go"');
    expect(card).toContain('class="title go"');
    expect(readFileSync('src/island/parts/Notch.svelte', 'utf8')).toContain('class="src"');
  });
});
