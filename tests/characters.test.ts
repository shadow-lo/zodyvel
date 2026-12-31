// Tatlı Zody'ler: karakter kaydı ve hareketlerin kuralları (yalnız transform/opacity, tek seferlik, arada mola).
import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { CHARACTERS, characterOf, noticeCharacter, shade, type CharacterId, type CharacterMood } from '../src/mascot/characters';
import { defaultSettings } from '../src/lib/types';
import { BLINK, lengthOf, moveFor, pauseFor, RISE, type Clip } from '../src/mascot/moves';

const IDS = Object.keys(CHARACTERS) as CharacterId[];
const MOODS: CharacterMood[] = ['idle', 'working', 'attention', 'question', 'done', 'error', 'music', 'sleep'];
const all: Clip[][] = [BLINK, RISE, ...IDS.flatMap(id => MOODS.flatMap(mood => [0, 1, 2, 3, 4, 5].map(turn => moveFor(id, mood, turn))))];

describe('kayıt', () => {
  it('sekiz karakter; Claude ve Codex dışındaki AI "Diğer AI" olur', () => {
    expect(IDS).toHaveLength(8);
    expect(['claude', 'codex', 'gemini'].map(characterOf)).toEqual(['claude', 'codex', 'other']);
  });
  it("Codex, Claude'un mavi hâli: ekranı ve göz yeri aynı, rengi farklı", () => {
    expect(CHARACTERS.codex.screen).toEqual(CHARACTERS.claude.screen);
    expect(CHARACTERS.codex.eyeX).toBe(CHARACTERS.claude.eyeX);
    expect(CHARACTERS.codex.color).not.toBe(CHARACTERS.claude.color);
  });
  it('haberin karakteri: planda Ajanda, oturumda o AI, geri kalanda Zody', () => {
    expect([noticeCharacter('agenda'), noticeCharacter('ai', 'codex'), noticeCharacter('ai', 'gemini'), noticeCharacter('ai'), noticeCharacter('pc')]).toEqual(['agenda', 'codex', 'other', 'zody', 'zody']);
  });
  it('renk açma ve koyultma', () => {
    expect(shade('#000000', 1)).toBe('rgb(255 255 255)');
    expect(shade('#ffffff', -1)).toBe('rgb(0 0 0)');
    expect(shade('#102030', 0)).toBe('rgb(16 32 48)');
  });
});

describe('hareketler', () => {
  it('yalnız transform ve opacity oynar; kareler 0’dan 1’e sırayla gider', () => {
    for (const clip of all.flat()) {
      for (const f of clip.frames) expect(Object.keys(f).filter(k => !['offset', 'easing', 'transform', 'opacity'].includes(k))).toEqual([]);
      const at = clip.frames.map(f => f.offset as number);
      expect(at[0]).toBe(0);
      expect(at.at(-1)).toBe(1);
      expect([...at].sort((a, b) => a - b)).toEqual(at);
    }
  });
  it('her hareket kısa sürede biter', () => {
    for (const clips of all) {
      expect(lengthOf(clips)).toBeGreaterThan(0);
      expect(lengthOf(clips)).toBeLessThanOrEqual(4500);
    }
  });
  it('oynayan her parça çizimde var', () => {
    const svg = readFileSync('src/mascot/Character.svelte', 'utf8');
    for (const part of new Set(all.flat().map(c => c.part))) expect(svg, part).toMatch(new RegExp(`data-p="${part}"|(star|note)\\('${part}'`));
  });
  it('hâlin hareketi önce gelir, sonra karakter kendi hareketlerini sırayla yapar', () => {
    const own = [moveFor('zody', 'idle', 0), moveFor('zody', 'idle', 1)];
    expect(moveFor('zody', 'idle', 2)).toEqual(own[0]);
    expect(moveFor('zody', 'done', 0).some(c => c.part === 'star1')).toBe(true);
    expect([1, 2].map(t => moveFor('zody', 'done', t))).toEqual(own);
    expect(moveFor('zody', 'done', 3)).toEqual(moveFor('zody', 'done', 0));
  });
  it('uyurken yalnız nefes alır', () => {
    for (const t of [0, 1, 2]) expect(moveFor('mail', 'sleep', t)).toEqual(moveFor('zody', 'sleep', 0));
  });
  it('mola 2,4 sn; Müzik çalarken 0,5 sn, dururken yine 2,4', () => {
    expect(pauseFor('github', 'working')).toBe(2400);
    expect(pauseFor('music', 'music')).toBe(500);
    expect(pauseFor('music', 'idle')).toBe(2400);
  });
});

describe('kapalıyken bugünkü Zody', () => {
  it("ayar kapalı gelir; Rust ve arayüz aynı", () => {
    expect(defaultSettings.appearance.cuteZody).toBe(false);
    expect(readFileSync('src-tauri/src/settings.rs', 'utf8')).toContain('cute_zody: false');
  });
  it('widget pencereleri karakterleri yalnız ayar açıkken indirir', () => {
    const face = readFileSync('src/widgets/Face.svelte', 'utf8');
    expect(face).toContain("if (wd.cute && !drawing) void import('../mascot/Character.svelte')");
    expect(face).not.toMatch(/^\s*import (?!type).*Character/m);
  });
  it("Dock ve çekmecenin kendisi karakterleri yüklemez", () => {
    for (const f of ['src/dock/Dock.svelte', 'src/dock/DockTile.svelte', 'src/widgets/Hero.svelte', 'src/widgets/Drawer.svelte']) {
      const text = readFileSync(f, 'utf8');
      expect(text, f).toContain('mascot/Zody.svelte');
      expect(text, f).not.toMatch(/mascot\/(Crew|Character)|mascot'/);
    }
  });
});
