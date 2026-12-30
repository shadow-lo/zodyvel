import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { EASE, enter, FLIP_MS, shift, SPRING, timing } from '../src/dock/flip';
import { FOOT } from '../src/dock/flyout/fit';
import { dragTo, makeRoom, moveInGroup } from '../src/dock/group';

describe('dock hareketi', () => {
  it('düzeye göre süre, gecikme ve eğri', () => {
    expect(timing('full', 360, { easing: SPRING, delay: 60 })).toEqual({ duration: 360, delay: 60, easing: SPRING });
    expect(timing('less', 360, { easing: SPRING, delay: 60 })).toEqual({ duration: 160, delay: 0, easing: EASE });
    expect(timing('less', 110)).toEqual({ duration: 110, delay: 0, easing: EASE });
    expect(timing('off', 360, { delay: 60 }).duration).toBe(1);
  });

  it('"Ayarla" ve "Bitti" karolar yer açınca belirir', () => {
    expect(enter('edit-add').delay).toBeGreaterThanOrEqual(250);
    for (const key of ['edit-add', 'edit-done', 't-music']) expect(enter(key).ms + enter(key).delay).toBeLessThanOrEqual(FLIP_MS);
  });

  it('sağ tıkta Dock panelin açılacağını düzenlemeden önce öğrenir', () => {
    // Sıra ters olursa "Ayarla" ve "Bitti" bir an görünüp karoları kaydırır.
    const rust = readFileSync('src-tauri/src/widgets.rs', 'utf8');
    const [expected, edit] = [rust.indexOf('dock::expect_settings(&app)'), rust.indexOf('dock::edit(&app, on)')];
    expect(expected).toBeGreaterThan(0);
    expect(expected).toBeLessThan(edit);
  });

  it('kıpırdamayan öğe canlandırılmaz', () => {
    const at = (left: number, top = 6) => ({ left, top, right: left + 36 });
    expect(shift(at(10), at(10.3))).toBeNull();
    expect(shift(at(10), at(48))).toBe('translate(-38px, 0px)');
  });
});

describe('dock sürükleme', () => {
  const item = (key: string, pinId: string | null) => ({ key, pinId });
  const all = [item('pin:a', 'a'), item('pin:b', 'b'), item('pin:c', 'c'), item('x', null), item('y', null)];

  it('hedef sıra grubun dışına taşmaz', () => {
    expect(dragTo(0, 90, 38, 3)).toBe(2);
    expect(dragTo(0, 900, 38, 3)).toBe(2);
    expect(dragTo(2, -900, 38, 3)).toBe(0);
    expect(dragTo(1, 15, 38, 3)).toBe(1);
  });

  it('diğerleri yer açar, sürüklenenin boşluğu hedefe gider', () => {
    expect([0, 1, 2, 3].map(i => makeRoom(i, 0, 2))).toEqual([2, -1, -1, 0]);
    expect([0, 1, 2, 3].map(i => makeRoom(i, 3, 1))).toEqual([0, 1, 1, -2]);
    expect([0, 1, 2].map(i => makeRoom(i, 1, 1) || 0)).toEqual([0, 0, 0]);
  });

  it('bırakınca yalnız kendi grubunda sıra değişir', () => {
    expect(moveInGroup(all, 'pin:a', 2).map(i => i.key)).toEqual(['pin:b', 'pin:c', 'pin:a', 'x', 'y']);
    expect(moveInGroup(all, 'y', 0).map(i => i.key)).toEqual(['pin:a', 'pin:b', 'pin:c', 'y', 'x']);
    expect(moveInGroup(all, 'yok', 0)).toEqual(all);
  });
});

describe('dock renkleri temadan', () => {
  const css = (file: string) => {
    const s = readFileSync(`src/dock/${file}`, 'utf8');
    return s.slice(s.indexOf('<style>'));
  };
  it('dock, karolar, paneller ve menüde sabit renk yok', () => {
    for (const file of ['Dock.svelte', 'DockTile.svelte', 'flyout/Flyout.svelte', 'flyout/Menu.svelte', 'flyout/Power.svelte', 'flyout/Volume.svelte', 'flyout/Tray.svelte', 'flyout/Tiles.svelte', 'preview/Preview.svelte'])
      // var(--x, #yedek) dışında onaltılık renk olmaz.
      expect(css(file).replace(/var\([^)]*\)/g, ''), file).not.toMatch(/#[0-9a-f]{3,8}\b(?![^{]*\{)/i);
  });
});

it('panelin alt payı Rust ile aynı', () => {
  const rust = readFileSync('src-tauri/src/dock/mod.rs', 'utf8');
  expect(Number(rust.match(/const FOOT: f64 = ([\d.]+)/)![1])).toBe(FOOT);
});
