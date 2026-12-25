import { readFileSync } from 'node:fs';
import { render } from 'svelte/server';
import { describe, expect, it } from 'vitest';
import { batteryRows, CORNER, cornerCells, MENU_PIXELS, PANEL_COLORS, pixSize, TILE_PIXELS } from '../src/dock/flyout/pixel-panel';
import Power from '../src/dock/flyout/Power.svelte';
import { TILE_IDS } from '../src/dock/tiles';
import { PIXEL_ICONS } from '../src/lib/pixel';

const read = (path: string) => readFileSync(new URL(`../${path}`, import.meta.url), 'utf8');

describe('Dock panelleri, Piksel', () => {
  it('stiller yalnız Piksel panelde geçerli, süren hareket yok', () => {
    const css = read('src/dock/flyout/pixel-panel.css').replace(/\/\*[\s\S]*?\*\//g, '');
    for (const m of css.matchAll(/([^{}]+)\{/g)) expect(m[1]!.trim()).toMatch(/^\.dk\.pixel\.pop/);
    expect(css).not.toMatch(/animation|transition|@keyframes/);
  });

  it('menüdeki ve widget panelindeki her simgenin kare haritası var', () => {
    const icons = /const ICONS[^{]*\{([\s\S]*?)\};/.exec(read('src/dock/flyout/Menu.svelte'))![1]!;
    expect(Object.keys(MENU_PIXELS).sort()).toEqual([...icons.matchAll(/^\s*(\w+):/gm)].map(m => m[1]).sort());
    expect(Object.keys(TILE_PIXELS).sort()).toEqual([...TILE_IDS].sort());
    for (const name of [...Object.values(MENU_PIXELS), ...Object.values(TILE_PIXELS), ...Object.keys(PANEL_COLORS)]) expect(PIXEL_ICONS).toContain(name);
  });

  it('güç panelinde "Hazırda beklet" yalnız Windows menüsünde açıksa var', () => {
    const names = (hibernate: boolean) => [...render(Power, { props: { hibernate } }).body.matchAll(/<span[^>]*>([^<]+)<\/span>/g)].map(m => m[1]);
    expect(names(true)).toEqual(['Kilitle', 'Uyku', 'Hazırda beklet', 'Oturumu kapat', 'Yeniden başlat', 'Kapat']);
    expect(names(false)).toEqual(['Kilitle', 'Uyku', 'Oturumu kapat', 'Yeniden başlat', 'Kapat']);
  });

  it('köşe resmi alanda kalır, iç kenarlarında söner', () => {
    for (const corner of ['end', 'start'] as const) {
      let bright = 0;
      let edge = 0;
      cornerCells(corner, (x, y, a) => {
        expect(x >= 0 && y >= 0 && x + 3 <= CORNER.w && y + 3 <= CORNER.h).toBe(true);
        const dx = corner === 'end' ? CORNER.w - x : x;
        const dy = corner === 'end' ? CORNER.h - y : y;
        if (dx > 280 || dy > 280) edge = Math.max(edge, a);
        else bright = Math.max(bright, a);
      });
      expect(edge).toBeLessThan(0.01);
      expect(bright).toBeGreaterThan(0.15);
    }
  });

  it('pil doluluğu gösterir, taşmaz; simge boyları karenin katı', () => {
    const full = (p: number) => batteryRows(p)[2]!.slice(1, 8).replace(/\./g, '').length;
    expect([-5, 0, 50, 100, 140].map(full)).toEqual([0, 0, 4, 7, 7]);
    for (const row of batteryRows(60)) expect(row).toHaveLength(11);
    expect([pixSize(11, 16), pixSize(11, 40), pixSize(7, 16), pixSize(7, 12)]).toEqual([22, 44, 14, 7]);
  });
});
