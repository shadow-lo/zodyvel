import { describe, expect, it } from 'vitest';
import { fit, GRID, land, merge, nudge, resize, resolve, setupOf, SIZES, sizeName, SPEC, toCss, toScreen, withSize, type Box, type Dir, type Grip, type Place, type Screen } from '../src/widgets/layout';
import { FIRST_WIDGETS, WIDGET_IDS, type WidgetId } from '../src/widgets/model';
import { notchCenter, notchPercent, type MapScreen } from '../src/settings/ScreenMap.svelte';
import type { WidgetPlace } from '../src/lib/types';

const A: Screen = { id: 'A', x: 0, y: 0, w: 1920, h: 1080, scale: 1, primary: true };
const B: Screen = { id: 'B', x: 1920, y: 0, w: 2880, h: 1620, scale: 1.5, primary: false };

const hit = (a: Box, b: Box) => a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h;

const screen = (id: string, w: number, h: number, scale = 1, primary = true): Screen => ({ id, x: 0, y: 0, w: w * scale, h: h * scale, scale, primary });
/** Hiçbiri üst üste binmiyor ve ekranından taşmıyor. */
function clean(places: readonly Place[], screens: readonly Screen[]): void {
  for (const p of places) {
    const s = screens.find(s => s.id === p.screen)!;
    expect(p.x >= 0 && p.y >= 0 && p.x + p.w <= s.w / s.scale && p.y + p.h <= s.h / s.scale, `${p.id} ekranda`).toBe(true);
    for (const o of places) if (o.id !== p.id && o.screen === p.screen) expect(hit(p, o), `${p.id} ve ${o.id}`).toBe(false);
  }
}

describe('kendiliğinden yerleşim', () => {
  it('kayıt yokken (eski sürüm) hepsi birincil ekrana, üst üste binmeden sığar', () => {
    const places = resolve(WIDGET_IDS, [], [B, A]);
    expect(places.map(p => p.id)).toEqual([...WIDGET_IDS]);
    for (const p of places) {
      expect(p.screen).toBe('A');
      expect(p.x + p.w).toBeLessThanOrEqual(1920);
      expect(p.y + p.h).toBeLessThanOrEqual(1080);
      for (const o of places) if (o.id !== p.id) expect(hit(p, o), `${p.id} ve ${o.id}`).toBe(false);
    }
  });

  it('kayıtlı yer korunur, yeni widget onun üstüne konmaz', () => {
    const first = resolve(['clock'], [], [A])[0]!;
    const [clock, music] = resolve(['clock', 'music'], [first], [A]);
    expect(clock).toEqual(first);
    expect(hit(clock!, music!)).toBe(false);
  });

  it('küçük ekranlarda ilk widget\'ların hepsi üst üste binmeden sığar', () => {
    for (const [w, h, scale] of [[1280, 720, 1], [1280, 720, 1.5], [1366, 768, 1], [1280, 800, 1], [1093, 614, 1.25], [1024, 768, 1], [853, 480, 1.5], [800, 600, 1]] as const) {
      const s = screen('A', w, h, scale);
      const places = resolve(FIRST_WIDGETS, [], [s]);
      expect(places, `${w}x${h}`).toHaveLength(FIRST_WIDGETS.length);
      clean(places, [s]);
    }
    // 1280x720'de okunaklı boyun altına inilmez.
    for (const p of resolve(FIRST_WIDGETS, [], [screen('A', 1280, 720)])) expect(Math.min(p.w, p.h)).toBeGreaterThanOrEqual(SIZES.s.h);
  });

  it('gerçekten sığmayan widget çizilmez, yığılmaz; ekran yoksa boş', () => {
    const tiny = screen('A', 480, 320);
    const places = resolve(WIDGET_IDS, [], [tiny]);
    expect(places.length).toBeGreaterThan(0);
    expect(places.length).toBeLessThan(WIDGET_IDS.length);
    clean(places, [tiny]);
    expect(resolve(WIDGET_IDS, [], [])).toEqual([]);
  });

  it('ana ekrana sığmayanlar ikinci ekrana geçer', () => {
    const both = [screen('A', 800, 600), screen('B', 1920, 1080, 1, false)];
    const places = resolve(WIDGET_IDS, [], both);
    expect(places).toHaveLength(WIDGET_IDS.length);
    expect(places.some(p => p.screen === 'B')).toBe(true);
    clean(places, both);
  });

  it('eski sürümden üst üste kayıtlı gelenler ayrılır, boştaki yerinde kalır', () => {
    const old = (id: WidgetId, x: number, y: number): WidgetPlace => ({ id, screen: 'A', x, y, w: 368, h: 176 });
    const saved = [old('music', 400, 400), old('note', 424, 424), old('github', 1000, 700)];
    const places = resolve(['music', 'note', 'github'], saved, [A]);
    clean(places, [A]);
    expect(places[0]).toMatchObject({ x: 400, y: 400 });
    expect(places[2]).toMatchObject({ x: 1000, y: 700 });
  });

  it('geri eklenen widget eski yeri dolduysa en yakın boş yere geçer, oradaki kımıldamaz', () => {
    const at = (id: WidgetId): WidgetPlace => ({ id, screen: 'A', x: 480, y: 480, w: 176, h: 176, setup: setupOf([A]) });
    const [music, clock] = resolve(['music', 'clock'], [at('music'), at('clock')], [A]);
    expect(music).toMatchObject({ x: 480, y: 480 });
    clean([music!, clock!], [A]);
  });
});

describe('ekran değişince', () => {
  const onB = { id: 'clock' as const, screen: 'B', x: 160, y: 160, w: 336, h: 160 };
  const both = [A, B];
  const saveAll = (saved: readonly WidgetPlace[], ids: readonly WidgetId[], screens: readonly Screen[], move?: Place) =>
    merge(saved, resolve(ids, saved, screens).map(p => (p.id === move?.id ? move : p)), screens);

  it('ikinci ekran çıkınca birincilde görünür, orada taşınsa bile ekran gelince eski yerine döner', () => {
    let saved = saveAll([], ['clock', 'music'], both, onB);
    const before = resolve(['clock', 'music'], saved, both);
    expect(before[0]).toEqual(onB);
    const alone = resolve(['clock', 'music'], saved, [A]);
    expect(alone.every(p => p.screen === 'A')).toBe(true);
    clean(alone, [A]);
    const moved = { ...alone[0]!, x: 320, y: 320 };
    saved = saveAll(saved, ['clock', 'music'], [A], moved);
    expect(resolve(['clock', 'music'], saved, [A])[0]).toEqual(moved);
    expect(resolve(['clock', 'music'], saved, both)).toEqual(before);
  });

  it('eski sürümün kaydı, ekranı takılı değilken silinmez', () => {
    const saved = saveAll([onB], ['clock', 'music'], [A]);
    expect(resolve(['clock'], saved, both)[0]).toMatchObject({ screen: 'B', x: 160, y: 160 });
  });

  it('çözünürlük düşüp geri çıkınca yerler birebir aynı; düşükken üst üste binmez', () => {
    const saved = saveAll([], WIDGET_IDS, [A]);
    const before = resolve(WIDGET_IDS, saved, [A]);
    for (const [w, h] of [[1280, 720], [1600, 900], [2560, 1440]] as const) {
      const s = screen('A', w, h);
      const there = resolve(WIDGET_IDS, saved, [s]);
      expect(there).toHaveLength(WIDGET_IDS.length);
      clean(there, [s]);
      const after = saveAll(saved, WIDGET_IDS, [s]);
      expect(resolve(WIDGET_IDS, after, [s]), 'yeniden başlatınca aynı').toEqual(there);
      expect(resolve(WIDGET_IDS, after, [A])).toEqual(before);
    }
  });

  it('sağdaki widget büyüyen ekranda sağda kalır', () => {
    const right: Place = { id: 'clock', screen: 'A', x: 1920 - 176 - 48, y: 96, w: 176, h: 176 };
    const saved = merge([], [right], [A]);
    expect(resolve(['clock'], saved, [screen('A', 2560, 1440)])[0]).toMatchObject({ x: 2560 - 176 - 48, y: 96 });
  });

  it('Windows ekran adlarını değiştirse de widget aynı boydaki ekranda kalır', () => {
    const big = screen('B', 2560, 1440, 1, false);
    const saved = saveAll([], ['clock', 'music'], [A, big], onB);
    const swapped = [{ ...A, id: 'B' }, { ...big, id: 'A' }];
    expect(resolve(['clock'], saved, swapped)[0]).toMatchObject({ screen: 'A', x: 160, y: 160 });
  });

  it('kaldırılan widget yerini hatırlar; en çok 6 düzen saklanır', () => {
    let saved = merge([], [onB], both);
    saved = saveAll(saved, ['music'], both);
    expect(resolve(['music', 'clock'], saved, both)[1]).toEqual(onB);
    for (let n = 0; n < 9; n++) saved = saveAll(saved, ['clock'], [screen('A', 1000 + n * 100, 900)]);
    expect(new Set(saved.map(p => p.setup)).size).toBe(6);
    expect(saved[0]!.setup).toBe('A@1800x900');
  });
});

describe('sürükleme', () => {
  const at = (id: WidgetId, x: number, y: number, w = 176, h = 176): Place => ({ id, screen: 'A', x, y, w, h });

  it('ölçekli ikinci ekrana bırakılınca o ekranın mantıksal konumuna, ızgaraya oturur', () => {
    const size = { w: 336, h: 160 };
    const css = { x: 1920 + 305, y: 151, w: 504, h: 240 };
    const p = land('clock', css, size, [], [A, B], 1)!.place;
    expect(p).toMatchObject({ screen: 'B', x: 208, y: 96, ...size });
    expect(p.x % GRID).toBe(0);
    const back = toCss(p, B, 1);
    expect(Math.abs(back.x - css.x)).toBeLessThanOrEqual(GRID * 1.5);
    expect(back.w).toBe(504);
  });

  it('ekran dışına bırakılan en yakın ekrana sığdırılır', () => {
    const l = land('clock', { x: -900, y: 2000, w: 336, h: 160 }, { w: 336, h: 160 }, [], [A, B], 1)!;
    expect(l.place).toMatchObject({ screen: 'A', x: 0, y: 1080 - 160 });
  });

  it('komşunun kenarına yaklaşınca hizalanır ve çizgi verir', () => {
    const l = land('clock', { x: 405, y: 700, w: 176, h: 176 }, SIZES.s, [at('music', 401, 200, 368)], [A], 1)!;
    expect(l.place.x).toBe(401);
    expect(l.guides).toEqual([{ axis: 'x', at: 401, from: 200, to: l.place.y + 176 }]);
    expect(land('clock', { x: 460, y: 700, w: 176, h: 176 }, SIZES.s, [at('music', 401, 200, 368)], [A], 1)!.guides).toEqual([]);
  });

  it('dolu yere bırakılan en yakın boş yere gider, komşu kımıldamaz', () => {
    const l = land('clock', { x: 500, y: 420, w: 176, h: 176 }, SIZES.s, [at('music', 400, 400)], [A], 1)!;
    expect(l.blocked).toBe(true);
    expect(l.place).toMatchObject({ x: 400 + 176 + 16 });
    clean([l.place, at('music', 400, 400)], [A]);
  });

  it('ekran doluysa yer yok (widget eski yerinde kalır)', () => {
    expect(land('clock', { x: 50, y: 50, w: 176, h: 176 }, SIZES.s, [at('music', 0, 0, 400, 400)], [screen('A', 420, 420)], 1)).toBeNull();
  });
});

describe('ayarlardaki ekran modeli', () => {
  const at = (id: WidgetId, x: number, y: number, screen = 'A'): Place => ({ id, screen, x, y, w: 176, h: 176 });

  it('model ölçeğinde bırakılan, masaüstünde aynı yere bırakılanla aynı yere oturur', () => {
    const others = [at('music', 400, 400)];
    for (const [x, y] of [[700, 300], [500, 420], [1990, 500]] as const) {
      const real = land('clock', { x, y, w: 176, h: 176 }, SIZES.s, others, [A, B], 1)!;
      const unit = 8;
      const model = land('clock', { x: x / unit, y: y / unit, w: 176 / unit, h: 176 / unit }, SIZES.s, others, [A, B], unit)!;
      expect(model.place).toEqual(real.place);
      expect(model.blocked).toBe(real.blocked);
    }
  });

  it('küçük modelde hizaya oturma payı büyütülebilir', () => {
    const drop = (magnet?: number) => land('clock', { x: 425, y: 700, w: 176, h: 176 }, SIZES.s, [at('music', 401, 200)], [A], 1, magnet)!;
    expect(drop().place.x).not.toBe(401);
    expect(drop(30).place.x).toBe(401);
  });

  it('ok tuşu ızgara adımıyla taşır; ızgara dışındaki önce ızgaraya oturur', () => {
    expect(nudge(at('clock', 160, 160), 'right', [], [A])).toMatchObject({ x: 176, y: 160 });
    expect(nudge(at('clock', 160, 160), 'up', [], [A], 5)).toMatchObject({ x: 160, y: 80 });
    expect(nudge(at('clock', 165, 160), 'right', [], [A])!.x % GRID).toBe(0);
  });

  it('komşuya gelince üstünden atlar, üst üste bindirmez', () => {
    const music = at('music', 400, 160);
    const next = nudge(at('clock', 224, 160), 'right', [music], [A])!;
    expect(next.x).toBeGreaterThanOrEqual(400 + 176);
    clean([next, music], [A]);
  });

  it('ekranın sonunda yandaki ekrana geçer, yanda ekran yoksa yer yok', () => {
    const edge = at('clock', 1920 - 176, 160);
    expect(nudge(edge, 'right', [], [A])).toBeNull();
    const next = nudge(edge, 'right', [], [A, B])!;
    expect(next).toMatchObject({ screen: 'B', x: 0 });
    expect(nudge(next, 'left', [], [A, B])).toMatchObject({ screen: 'A', x: 1920 - 176 });
  });

  it('başka ekrana aynı yerine gider, orası doluysa yanına', () => {
    expect(toScreen(at('clock', 320, 160), B, [], [A, B])).toMatchObject({ screen: 'B', x: 320, y: 160 });
    const music = at('music', 320, 160, 'B');
    const next = toScreen(at('clock', 320, 160), B, [music], [A, B])!;
    expect(next.screen).toBe('B');
    clean([next, music], [A, B]);
  });

  it('klavyeyle gezinti hiçbir zaman üst üste bindirmez', () => {
    let places = resolve(WIDGET_IDS, [], [A, B]);
    const dirs: Dir[] = ['right', 'down', 'left', 'up'];
    for (let i = 0; i < 400; i++) {
      const p = places[(i * 7) % places.length]!;
      const next = nudge(p, dirs[(i * 5 + (i >> 3)) % 4]!, places, [A, B], i % 3 ? 1 : 5);
      if (next) places = places.map(o => (o.id === next.id ? next : o));
      clean(places, [A, B]);
    }
  });

  it('çentik: yüzde ile yer birbirini tutar, alanın dışına taşmaz', () => {
    const s: MapScreen = { ...A, top: 0, bottom: 1032 };
    expect(notchCenter(s, 50, 124)).toBe(540);
    expect(notchPercent(s, 540, 124)).toBe(50);
    expect(notchCenter(s, 0, 124)).toBe(16 + 62);
    expect(notchCenter(s, 100, 124)).toBe(1032 - 16 - 62);
    expect(notchCenter(s, notchPercent(s, 5000, 124), 124)).toBeCloseTo(1032 - 16 - 62, 0);
  });
});

describe('rastgele kullanım', () => {
  it('taşıma, boyutlandırma ve ekran değişimi hiçbir zaman üst üste bindirmez', () => {
    let seed = 7;
    const rnd = (n: number) => (seed = (seed * 1103515245 + 12345) % 2147483648) % n;
    const setups = [[A, B], [screen('A', 1280, 720)], [A], [screen('A', 1280, 720), { ...screen('B', 1280, 720, 1, false), x: 1280 }]];
    const grips: Grip[] = ['n', 's', 'e', 'w', 'ne', 'nw', 'se', 'sw'];
    let saved: WidgetPlace[] = [];
    for (let n = 0; n < 400; n++) {
      const screens = setups[Math.floor(n / 25) % setups.length]!;
      const places = resolve(WIDGET_IDS, saved, screens);
      expect(places).toHaveLength(WIDGET_IDS.length);
      clean(places, screens);
      const p = places[rnd(places.length)]!;
      const s = screens.find(s => s.id === p.screen)!;
      const others = places.filter(o => o.id !== p.id && o.screen === p.screen);
      const kind = rnd(3);
      const next =
        kind === 0
          ? land(p.id, { x: rnd(4000), y: rnd(1400), w: p.w, h: p.h }, p, places, screens, 1)?.place
          : kind === 1
            ? { ...p, ...resize(p.id, p, grips[rnd(8)]!, rnd(900) - 450, rnd(900) - 450, s, others) }
            : withSize(p, (['s', 'm', 'l'] as const)[rnd(3)]!, s, places);
      const shown = places.map(o => (o.id === p.id && next ? next : o));
      clean(shown, screens);
      saved = merge(saved, shown, screens);
      expect(resolve(WIDGET_IDS, saved, screens), 'kaydedilen aynen geri gelir').toEqual(shown);
    }
  });
});

describe('boyutlandırma', () => {
  const start = { x: 320, y: 320, w: 336, h: 160 };

  it('serbest boy: sağ alt köşe büyütür, sol üst köşe karşı köşeyi yerinde tutar', () => {
    expect(resize('clock', start, 'se', 100, 50, A)).toEqual({ x: 320, y: 320, w: 432, h: 208 });
    const nw = resize('clock', start, 'nw', -64, -32, A);
    expect(nw).toEqual({ x: 256, y: 288, w: 400, h: 192 });
    expect([nw.x + nw.w, nw.y + nw.h]).toEqual([656, 480]);
  });

  it('en küçük boyun altına ve ekranın dışına çıkmaz', () => {
    const small = resize('clock', start, 'nw', 5000, 5000, A);
    expect(small).toMatchObject(SPEC.clock.min);
    expect(small.x + small.w).toBe(656);
    const big = resize('clock', start, 'se', 9000, 9000, A);
    expect([big.x + big.w, big.y + big.h]).toEqual([1920, 1080]);
  });

  it('komşuya gelince durur; hazır boya yer yoksa en yakın boş yere geçer', () => {
    const wall = { x: 800, y: 300, w: 176, h: 176 };
    const wide = resize('clock', start, 'e', 900, 0, A, [wall]);
    expect(wide.x + wide.w).toBe(800 - 16);
    const corner = resize('clock', start, 'se', 900, 400, A, [wall]);
    expect(hit(corner, wall)).toBe(false);
    const p = withSize({ id: 'clock', screen: 'A', x: 640, y: 300, w: 144, h: 144 }, 'l', A, [{ id: 'music', screen: 'A', ...wall }])!;
    expect(hit(p, wall)).toBe(false);
    expect([p.w, p.h]).toEqual([368, 368]);
  });

  it('hazır boylar; kenarda taşarsa içeri kayar', () => {
    const p = withSize({ id: 'clock', screen: 'A', x: 1700, y: 900, w: 160, h: 160 }, 'l', A)!;
    expect(p).toMatchObject({ x: 1920 - SIZES.l.w, y: 1080 - SIZES.l.h });
    expect(sizeName(p)).toBe('l');
    expect(sizeName({ ...p, w: 352 })).toBeNull();
  });

  it('her widget en küçük boyundan büyük başlar', () => {
    for (const id of WIDGET_IDS) {
      const s = SIZES[SPEC[id].start];
      expect(fit(id, { x: 0, y: 0, w: s.w, h: s.h }, A)).toMatchObject({ w: s.w, h: s.h });
    }
  });
});
