import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { defaultSettings, type StartWidgets } from '../src/lib/types';
import { feedsOf, NO_FEEDS, zodyShort, type Feeds } from '../src/start/model';
import { add, defaults, dragSizes, dropAt, fits, free, gripSize, merge, neededFeeds, nudge, place, put, remove, resize, tileOf, visible, WIDGETS, type Size, type Tile, type WidgetId, type ZoneId } from '../src/start/widgets';

const none = NO_FEEDS;
const all = Object.fromEntries(Object.keys(none).map(k => [k, true])) as unknown as Feeds;
/** "music:M clock:S" */
const tiles = (text: string): Tile[] => (text ? text.split(' ').map(x => ({ id: x.split(':')[0] as WidgetId, size: x.split(':')[1] as Size })) : []);
const text = (list: readonly Tile[] | null | undefined) => list?.map(t => `${t.id}:${t.size}`).join(' ');
const saved = (patch: Partial<StartWidgets>): StartWidgets => ({ island: null, left: null, right: null, hidden: false, ...patch });

describe('karoların sığması', () => {
  it('CSS "row dense" gibi ilk boş yere koyar, geride kalan boşluğu doldurur', () => {
    expect(place('island', tiles('sessions:L calendar:L weather:S todos:S music:M'))).toEqual([{ col: 0, row: 0 }, { col: 2, row: 0 }, { col: 4, row: 0 }, { col: 5, row: 0 }, { col: 4, row: 1 }]);
    // Bant kenarı: S'den sonra gelen M alta iner, sonraki S üstteki boşluğa döner.
    expect(place('left', tiles('clock:S music:M weather:S'))).toEqual([{ col: 0, row: 0 }, { col: 0, row: 1 }, { col: 1, row: 0 }]);
  });

  it('toplam yer yetse de parçalı boşluğa sığmaz', () => {
    expect(fits('left', tiles('clock:M calendar:L'))).toBe(true);
    expect(fits('left', tiles('clock:S calendar:L weather:S'))).toBe(true);
    expect(fits('left', tiles('music:L calendar:L'))).toBe(false);
    const list = tiles('clock:S calendar:L sessions:L');
    expect([free('island', list), fits('island', [...list, { id: 'music', size: 'M' }]), fits('island', [...list, { id: 'music', size: 'L' }])]).toEqual([3, false, false]);
  });
});

describe('varsayılan yerleşim', () => {
  it('hiç düzenlenmemiş alan', () => {
    expect(text(defaults('island', all))).toBe('sessions:L calendar:L limit:S todos:S music:M');
    expect(text(defaults('left', all))).toBe('clock:M calendar:L');
    expect(text(defaults('right', all))).toBe('music:L limit:S todos:S');
  });

  it('Kalan hak kapalıysa (varsayılan) yerini Hava alır', () => {
    const on = { ...all, limits: false };
    expect(text(defaults('island', on))).toBe('sessions:L calendar:L weather:S todos:S music:M');
    expect(text(defaults('right', on))).toBe('music:L weather:S todos:S');
    expect(feedsOf(defaultSettings).limits).toBe(false);
  });

  it('Hava da kapalıysa yerine Saat; Bantta Saat solda olduğu için sağda yer genişler', () => {
    const on = { ...all, limits: false, weather: false };
    expect(text(defaults('island', on))).toBe('sessions:L calendar:L clock:S todos:S music:M');
    expect(text(defaults('right', on))).toBe('music:L todos:M');
    expect(text(defaults('island', { ...on, ai: false }))).toBe('clock:L calendar:L todos:S music:M');
    expect(text(defaults('island', none))).toBe('clock:L');
  });

  it('her modül bileşiminde sığar, bir widget bir kez durur', () => {
    const keys: (keyof Feeds)[] = ['ai', 'plans', 'todos', 'music', 'weather', 'limits'];
    for (let bits = 0; bits < 64; bits++) {
      const on = Object.assign({ ...none }, Object.fromEntries(keys.map((k, i) => [k, !!(bits & (1 << i))])));
      for (const zone of ['island', 'left', 'right'] as ZoneId[]) expect(fits(zone, defaults(zone, on)), `${zone} ${bits}`).toBe(true);
      for (const look of ['island', 'band'] as const) {
        const ids = Object.values(visible(undefined, look, on)).flat().map(t => t.id);
        expect(new Set(ids).size).toBe(ids.length);
      }
    }
  });
});

describe('kayıt ve kapalı modüller', () => {
  it('eski ayar dosyasında alan yok: varsayılan gelir', () => {
    expect(defaultSettings.start?.widgets).toBeUndefined();
    expect(text(visible(undefined, 'island', all).island)).toBe(text(defaults('island', all)));
    expect(text(visible(saved({ left: [] }), 'band', all).left)).toBe('');
  });

  it('kapalı modülün widget\'ı görünmez, seçimi saklanır ve modül açılınca geri gelir', () => {
    const was = saved({ island: tiles('music:L calendar:M clock:S') });
    const off = { ...all, music: false };
    const seen = visible(was, 'island', off);
    expect(text(seen.island)).toBe('calendar:M clock:S');
    const next = merge(was, remove(seen, 'clock'), off);
    expect(text(next.island)).toBe('music:L calendar:M');
    expect(text(visible(next, 'island', all).island)).toBe('music:L calendar:M');
    expect([next.left, next.right]).toEqual([null, null]);
  });

  it('modül açılınca ya da bozuk kayıtta taşan karo küçülür, hiç sığmayan görünmez', () => {
    expect(text(visible(saved({ island: tiles('sessions:L calendar:L music:L todos:L') }), 'island', all).island)).toBe('sessions:L calendar:L music:L');
    expect(text(visible(saved({ left: tiles('clock:M calendar:M music:L') }), 'band', all).left)).toBe('clock:M calendar:M music:M');
  });

  it('kapalı modülün ve alanda olmayan widget\'ın verisi istenmez', () => {
    expect(neededFeeds(all, [])).toEqual({ ...none, ai: true });
    expect(neededFeeds(all, ['clock', 'music', 'note'])).toEqual({ ...none, ai: true, music: true });
    for (const [id, feed] of [['limit', 'limits'], ['usage', 'usage'], ['changes', 'git'], ['timer', 'timer'], ['system', 'system']] as const) {
      expect(neededFeeds(all, [id]), id).toEqual({ ...none, ai: true, [feed]: true });
      expect(neededFeeds({ ...all, [feed]: false }, [id]), id).toEqual({ ...none, ai: true });
    }
    // Varsayılan yerleşim dosya okutmaz, ölçüm yaptırmaz.
    for (const look of ['island', 'band'] as const) expect(neededFeeds(all, Object.values(visible(undefined, look, all)).flat().map(t => t.id))).toMatchObject({ usage: false, git: false, system: false });
    expect(neededFeeds(all, ['calendar'])).toMatchObject({ plans: true, todos: false, weather: true });
    expect(neededFeeds(none, WIDGETS.map(w => w.id))).toEqual(none);
    const settings = { modules: { ...defaultSettings.modules, music: false, noAi: true }, features: defaultSettings.features };
    const on = feedsOf(settings);
    expect(neededFeeds(on, Object.values(visible(undefined, 'island', on)).flat().map(t => t.id))).toEqual({ ...none, plans: true, todos: true });
  });

  it('Rust aynı widget\'ları tanır', () => {
    const known = /const KNOWN: \[&str; \d+\] = \[([^\]]+)\]/.exec(readFileSync('src-tauri/src/start/tiles.rs', 'utf8'))![1]!;
    expect([...known.matchAll(/"(\w+)"/g)].map(m => m[1])).toEqual(WIDGETS.map(w => w.id));
  });
});

describe('düzenleme', () => {
  const zones = { left: tiles('clock:M calendar:L'), right: tiles('music:L') };

  it('listeden ekleme: yer varsa orta, yoksa küçük boy; yer yoksa eklenmez', () => {
    expect(text(add(zones, 'weather')?.right)).toBe('music:L weather:M');
    expect(text(add({ island: tiles('sessions:L calendar:L music:L') }, 'clock')?.island)).toBeUndefined();
    expect(text(add({ island: tiles('sessions:L calendar:L music:M todos:S') }, 'clock')?.island)).toBe('sessions:L calendar:L music:M todos:S clock:S');
  });

  it('sığmayan boy verilmez', () => {
    expect(resize(zones, 'clock', 'L')).toBeNull();
    expect(text(resize(zones, 'clock', 'S')?.left)).toBe('clock:S calendar:L');
    expect(resize(zones, 'todos', 'S')).toBeNull();
  });

  it('öbür kenara geçen karo sığana kadar küçülür, kendi alanında küçülmez', () => {
    expect(dragSizes(zones, 'calendar', 'left', 'L')).toEqual(['L', 'L']);
    const next = put(zones, 'calendar', 'right', 1, dragSizes(zones, 'calendar', 'right', 'L'))!;
    expect([text(next.left), text(next.right)]).toEqual(['clock:M', 'music:L calendar:M']);
    // Geri dönünce ilk boyuna kavuşur.
    expect(text(put(next, 'calendar', 'left', 0, dragSizes(next, 'calendar', 'left', 'L'))?.left)).toBe('calendar:L clock:M');
    expect(put({ island: tiles('sessions:L calendar:L music:L') }, 'clock', 'island', 0, ['M', 'S'])).toBeNull();
  });

  it('oklar yeri gerçekten değiştirir, Bantta uçtan öbür kenara geçer', () => {
    expect(text(nudge(zones, 'clock', 1)?.left)).toBe('calendar:L clock:M');
    expect(nudge(zones, 'clock', -1)).toBeNull();
    expect(text(nudge(zones, 'calendar', 1)?.right)).toBe('calendar:M music:L');
    expect(nudge({ island: tiles('clock:S') }, 'clock', 1)).toBeNull();
    // Sıra değişse de yeri aynı kalan adım atlanır.
    const odd = { island: tiles('weather:S sessions:L todos:S') };
    const moved = nudge(odd, 'todos', -1);
    expect(moved && place('island', moved.island!)).not.toEqual(place('island', odd.island));
  });

  it('bırakılan yer ve tutamağın boyu', () => {
    const rects = [{ left: 0, top: 0, width: 100, height: 100 }, { left: 108, top: 0, width: 100, height: 100 }];
    expect([10, 70, 120, 190].map(x => dropAt(rects, { x, y: 50 }))).toEqual([0, 1, 1, 2]);
    expect(dropAt(rects, { x: 10, y: 150 })).toBe(2);
    const cell = { w: 130, h: 107 };
    expect([gripSize(120, 100, cell), gripSize(250, 100, cell), gripSize(250, 200, cell)]).toEqual(['S', 'M', 'L']);
    expect(tileOf(zones, 'music')?.size).toBe('L');
  });
});

describe('küçük oturum karosu', () => {
  const agent = (project: string, status: string) => ({ id: project, project, status, statusSince: Date.now(), lastSeen: Date.now(), steps: [] }) as never;
  it('en öndeki durumun sayısı ve sahibi', () => {
    expect(zodyShort([], Date.now())).toEqual({ title: 'Sakin', sub: 'açık oturum yok' });
    expect(zodyShort([agent('a', 'done'), agent('b', 'waiting_approval'), agent('c', 'waiting_input')], Date.now())).toEqual({ title: '2 bekliyor', sub: 'b ve 1 oturum' });
  });
});
