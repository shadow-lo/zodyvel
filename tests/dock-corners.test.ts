import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { APART, APP_GAP, APP_MIN, EDGE, layoutCorners } from '../src/dock/corners';
import { firstForm, layoutTiles, formW, SMALL_GAP, TILE_GAP, TILE_IDS } from '../src/dock/tiles';

/** Tarayıcıda ölçülen enler: Zody ve iç boşluklar, sistem parçası (tepside üç simge). */
const LARGE = { face: 72, system: 450, pad: 22, button: 50 };
const SMALL = { face: 48, system: 330, pad: 12, button: 36 };

describe('Köşeler yerleşimi', () => {
  it('az uygulamada orta parça ekranın tam ortasında, düğme tam boy', () => {
    for (const screen of [1920, 1366]) {
      const r = layoutCorners({ ...LARGE, screen, apps: 6 });
      expect(r.left + r.width / 2).toBe(screen / 2);
      expect(r.button).toBe(50);
      expect(r.width).toBe(22 + 6 * 52 - 2);
      expect(r.room).toBe(r.left - APART - EDGE - LARGE.face);
    }
  });

  it('hiçbir genişlikte ve sayıda parçalar birbirine binmez', () => {
    for (const [size, gap, small] of [[LARGE, TILE_GAP, false], [SMALL, SMALL_GAP, true]] as const)
      for (const screen of [1280, 1366, 1536, 1920, 2560])
        for (let apps = 0; apps <= 36; apps++) {
          const r = layoutCorners({ ...size, screen, apps, empty: 250 });
          if (r.button === APP_MIN) continue;
          const tiles = layoutTiles(TILE_IDS, r.room, {}, small).reduce((n, t) => n + formW(t.id, t.form, small) + gap, 0);
          expect(EDGE + size.face + tiles + APART, `${screen} ${apps}`).toBeLessThanOrEqual(r.left);
          expect(r.left + r.width, `${screen} ${apps}`).toBeLessThanOrEqual(screen - EDGE - size.system - APART);
          expect(r.width).toBeLessThanOrEqual(size.pad + Math.max(250, apps * (size.button + APP_GAP)));
        }
  });

  it('uygulama arttıkça karolar önce daralır, sonra gizlenir; orta en son kayar', () => {
    // Sağ parça dar: ortayı yalnız sol taraf sıkıştırır.
    const at = (apps: number) => layoutCorners({ ...LARGE, system: 60, screen: 1920, apps });
    const forms = (apps: number) => layoutTiles(TILE_IDS, at(apps).room).map(t => t.form);
    const steps = Array.from({ length: 34 }, (_, n) => n + 1);
    const mini = steps.find(n => forms(n).some((f, i) => f !== firstForm(TILE_IDS[i]!)))!;
    const hidden = steps.find(n => forms(n).length < TILE_IDS.length)!;
    const moved = steps.find(n => at(n).left + at(n).width / 2 !== 960)!;
    expect(mini).toBeLessThan(hidden);
    expect(hidden).toBeLessThan(moved);
    expect(forms(moved)).toEqual([]);
    expect(at(moved).room).toBe(0);
  });

  it('sağ parçaya değince orta sola kayar, iki yanın arasına sığmayınca düğmeler küçülür', () => {
    const wide = layoutCorners({ ...LARGE, screen: 1920, apps: 20 });
    expect(wide.button).toBe(50);
    expect(wide.left + wide.width).toBe(1920 - EDGE - LARGE.system - APART);
    const narrow = layoutCorners({ ...LARGE, screen: 1366, apps: 20 });
    expect(narrow.button).toBeLessThan(50);
    expect(narrow.button).toBeGreaterThan(30);
    expect(narrow.room).toBeGreaterThanOrEqual(0);
    expect(layoutCorners({ ...LARGE, screen: 640, apps: 60 }).button).toBe(APP_MIN);
  });

  it('görünüm adları ve boşluklar kodun her yerinde aynı', () => {
    const read = (path: string) => readFileSync(new URL(`../${path}`, import.meta.url), 'utf8');
    const dock = read('src/dock/Dock.svelte');
    const rust = /pub enum DockStyle \{([\s\S]*?)\n\}/.exec(read('src-tauri/src/dock/mod.rs'))![1]!;
    const styles = [...rust.matchAll(/^\s+([A-Z]\w+),/gm)].map(m => m[1]!.toLowerCase());
    expect(styles).toEqual(['pill', 'islands', 'corners', 'bar']);
    for (const file of [dock, read('src/settings/pages/Dock.svelte')])
      expect([.../type Style = ([^;]+);/.exec(file)![1]!.matchAll(/'(\w+)'/g)].map(m => m[1])).toEqual(styles);
    const css = /\.dk\.corners \{([^}]+)\}/.exec(dock)![1]!;
    expect(css).toContain(`gap: ${APART}px`);
    expect(css).toContain(`padding: 0 ${EDGE}px`);
    // Düzenleme bitince kaybolan "Ayarla" ve "Bitti" kopyaları ölçüye girmez; yoksa karolar dar kalırdı.
    expect(dock).toContain("querySelectorAll<HTMLElement>('.row > .edit')");
  });
});
