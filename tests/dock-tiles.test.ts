import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { applyPreset, cleanTiles, firstForm, formW, layoutTiles, lookOf, PRESETS, reorder, shiftTile, SMALL_GAP, TILE_GAP, TILE_IDS, TILES, type Looks, type TileId } from '../src/dock/tiles';

const rust = readFileSync('src-tauri/src/dock/mod.rs', 'utf8');
const words = (text: string) => [...text.matchAll(/"(\w+)"/g)].map(m => m[1]);

describe("dock widget'ları", () => {
  it('bilinmeyen ve yinelenen kimlik atılır, sıra korunur', () => {
    expect(cleanTiles(['timer', 'x', 'music', 'timer'])).toEqual(['timer', 'music']);
    expect(cleanTiles(undefined)).toEqual([]);
  });

  it("her widget'ın en dar biçimi mini, küçük boy büyükten dar", () => {
    for (const id of TILE_IDS)
      for (const form of Object.keys(TILES[id].forms)) {
        expect(formW(id, form, true), `${id} ${form}`).toBeLessThan(formW(id, form, false));
        if (form !== 'mini') for (const small of [true, false]) expect(formW(id, 'mini', small), `${id} ${form}`).toBeLessThan(formW(id, form, small));
      }
  });

  it('ayar yoksa varsayılan; bozuk ya da o widgetta olmayan seçenek etkisiz', () => {
    expect(lookOf({}, 'music')).toEqual({ form: 'ad', need: false, act: false });
    // Suya tıklamak eskiden beri bardak ekler.
    expect(lookOf({}, 'water').act).toBe(true);
    expect(lookOf({ music: { form: 'grafik', need: true, act: true } }, 'music')).toEqual({ form: 'ad', need: true, act: true });
    expect(lookOf({ weather: { form: '', need: true, act: true } }, 'weather')).toEqual({ form: 'simdi', need: false, act: false });
  });

  it('yer azalınca önce mini olur, sonra gizlenir; ilk sıradaki biçimini korur', () => {
    const forms = (room: number, small: boolean, looks: Looks = {}) => layoutTiles(TILE_IDS, room, looks, small).map(t => t.form);
    const wanted = TILE_IDS.map(firstForm);
    for (const small of [true, false]) {
      const gap = small ? SMALL_GAP : TILE_GAP;
      expect(forms(5000, small)).toEqual(wanted);
      const min = TILE_IDS.reduce((n, id) => n + formW(id, 'mini', small) + gap, 0);
      expect(forms(min, small)).toEqual(TILE_IDS.map(() => 'mini'));
      expect(layoutTiles(TILE_IDS, min - 1, {}, small)).toHaveLength(TILE_IDS.length - 1);
      expect(layoutTiles(TILE_IDS, -10, {}, small)).toEqual([]);
      const first = TILE_IDS[0];
      expect(forms(min + formW(first, firstForm(first), small) - formW(first, 'mini', small), small)[0]).toBe(firstForm(first));
      // Hiçbir genişlikte ayrılan yer aşılmaz.
      for (let room = 0; room < 1600; room += 7) {
        const row = layoutTiles(TILE_IDS, room, {}, small);
        expect(row.reduce((n, t) => n + formW(t.id, t.form, small) + gap, 0)).toBeLessThanOrEqual(room);
      }
    }
    expect(forms(5000, false, { ai: { form: 'mini', need: false, act: false } })[0]).toBe('mini');
  });

  it('sürükleyince sıra değişir, çizilmeyen karo yerinde kalır', () => {
    const centers = { music: 100, water: 200, system: 300 };
    expect(reorder(['music', 'water', 'system'], ['music', 'water', 'system'], 'music', 250, centers)).toEqual(['water', 'music', 'system']);
    expect(reorder(['music', 'weather', 'water', 'system'], ['music', 'water', 'system'], 'system', 50, centers)).toEqual(['system', 'weather', 'music', 'water']);
    expect(reorder(['music', 'water'], ['music', 'water'], 'water', 210, centers)).toEqual(['music', 'water']);
  });

  it('sola ve sağa alma kenarda durur', () => {
    const ids: TileId[] = ['ai', 'music', 'water'];
    expect(shiftTile(ids, 'music', -1)).toEqual(['music', 'ai', 'water']);
    expect(shiftTile(ids, 'music', 1)).toEqual(['ai', 'water', 'music']);
    expect(shiftTile(ids, 'ai', -1)).toEqual(ids);
    expect(shiftTile(ids, 'water', 1)).toEqual(ids);
    expect(shiftTile(ids, 'timer', 1)).toEqual(ids);
  });

  it('hazır düzenler geçerli biçim kullanır ve diğer seçimleri korur', () => {
    for (const rows of Object.values(PRESETS)) for (const [id, form] of rows) expect(TILES[id].forms[form], `${id} ${form}`).toBeDefined();
    const looks: Looks = { ai: { form: 'mini', need: true, act: true }, water: { form: 'bardak', need: false, act: false } };
    const next = applyPreset('Kodlama', looks);
    expect(next.widgets).toEqual(['ai', 'github', 'system', 'timer', 'todos']);
    expect(next.looks.ai).toEqual({ form: 'durum', need: true, act: true });
    expect(next.looks.water).toEqual(looks.water);
  });

  it('kimlikler ve biçimler Rust ile aynı', () => {
    expect(words(rust.match(/pub const TILE_IDS: \[&str; \d+\] = \[([^\]]+)\]/)![1]!)).toEqual([...TILE_IDS]);
    const forms = new Set(TILE_IDS.flatMap(id => Object.keys(TILES[id].forms)));
    expect(new Set(words(rust.match(/const TILE_FORMS: \[&str; \d+\] = \[([^\]]+)\]/)![1]!))).toEqual(forms);
  });
});
