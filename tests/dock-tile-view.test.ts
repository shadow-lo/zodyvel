import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { aiLines, areaPath, calendarTile, doneShare, githubTile, isHot, limitRows, missingTiles, needed, sampleData, tileTitle, warmthPath, type TileData } from '../src/dock/tile-view';
import { TILE_IDS, TILES } from '../src/dock/tiles';
import { EMPTY_ZODY } from '../src/dock/zody';

const now = new Date(2026, 11, 22, 14, 40).getTime();
const base: TileData = { ...sampleData(now) };
const at = (patch: Partial<TileData>): TileData => ({ ...base, ...patch });

describe('dock karosunun içeriği', () => {
  it('Zody: en acil olan üst satırda', () => {
    const z = { ...EMPTY_ZODY, sessions: 3, dots: ['waiting_approval', 'running', 'running'] as const };
    expect(aiLines({ ...z, dots: [...z.dots], approvals: 2, state: 'approval' })).toEqual({ a: '2 onay bekliyor', b: '2 iş çalışıyor' });
    expect(aiLines({ ...z, dots: ['error'], approvals: 0, state: 'error' }).a).toBe('Bir işte hata var');
    expect(aiLines({ ...z, dots: ['running'], approvals: 0, state: 'working' })).toEqual({ a: '1 iş çalışıyor', b: '3 oturum açık' });
    expect(aiLines(EMPTY_ZODY)).toEqual({ a: 'Zody boşta', b: 'Açık oturum yok' });
  });

  it('kalan hak: en son kullanılan hesap, kalan yüzde', () => {
    const account = (slot: 1 | 2, seen: number, pct: number) => ({ slot, label: 'Ad', dir: '', entry: 'cli', at: seen, fiveHour: { pct, resetsAt: now + 1e7 }, sevenDay: null });
    expect(limitRows([account(1, now - 9e5, 10), account(2, now, 80)], now)?.map(r => [r.label, r.left, r.tone])).toEqual([['5 sa', 20, 'warn']]);
    expect(limitRows([{ ...account(1, 0, 0), fiveHour: null }], now)).toBeNull();
    expect(limitRows([], now)).toBeNull();
  });

  it('yük eşiği: geç kapanır, sınırda yanıp sönmez; bellek tek başına kolay tetiklemez', () => {
    const load = (cpu: number, ram = 8) => ({ cpu, ramUsedGb: ram, ramTotalGb: 16 });
    expect(isHot(load(84), false)).toBe(false);
    expect(isHot(load(85), false)).toBe(true);
    expect(isHot(load(72), true)).toBe(true);
    expect(isHot(load(69), true)).toBe(false);
    expect(isHot(load(10, 14.2), false)).toBe(false);
    expect(isHot(load(10, 15.2), false)).toBe(true);
    expect(isHot(null, true)).toBe(true);
  });

  it('"yalnız gerekince" koşulları', () => {
    expect(needed('ai', at({ zody: EMPTY_ZODY }), false)).toBe(false);
    expect(needed('ai', base, false)).toBe(true);
    expect(needed('music', at({ music: { ...base.music!, playing: false } }), false)).toBe(false);
    expect(needed('water', at({ glasses: 8 }), false)).toBe(false);
    expect(needed('water', base, false)).toBe(true);
    expect(needed('system', base, false)).toBe(false);
    expect(needed('system', base, true)).toBe(true);
    expect(needed('todos', at({ todos: [{ id: 1, text: 'x', done: true, tag: '' }] }), false)).toBe(false);
    expect(needed('timer', base, false)).toBe(false);
    expect(needed('timer', at({ meters: [{ ...base.meters[0]!, endsAt: now + 1000 }] }), false)).toBe(true);
    expect(needed('timer', at({ meters: [{ ...base.meters[0]!, leftMs: 0 }] }), false)).toBe(true);
    expect(needed('github', base, false)).toBe(true);
    expect(needed('github', at({ nobet: { ...base.nobet!, on: false } }), false)).toBe(false);
    // Plan 16:00'da: 14:40'ta daha 80 dakika var, 15:00'te bir saat kaldı, sürerken de görünür, bitince gider.
    const clock = (h: number, m: number) => at({ now: new Date(2026, 11, 22, h, m).getTime() });
    expect([clock(14, 40), clock(15, 0), clock(16, 30), clock(17, 10)].map(d => needed('calendar', d, false))).toEqual([false, true, true, false]);
    // Seçeneği olmayan widget hep görünür.
    for (const id of TILE_IDS) if (!TILES[id].need) expect(needed(id, base, false)).toBe(true);
  });

  it('GitHub: sayılar ve parçalar; depo adı hiçbir yerde yok', () => {
    const g = githubTile({ ...base.nobet!, ciRed: ['gizli/depo'] });
    expect(g.counts.map(c => c.n)).toEqual([1, 2, 1]);
    expect(g.bars).toEqual(['bad', 'warn', 'ok']);
    expect(g.b).toBe('2 haber daha');
    expect(JSON.stringify(g)).not.toContain('depo');
    expect(tileTitle('github', at({ nobet: { ...base.nobet!, ciRed: ['gizli/depo'] } }))).not.toContain('gizli');
    expect(githubTile({ ...base.nobet!, on: false }).a).toBe('Nöbet kapalı');
    expect(githubTile({ ...base.nobet!, ciRedCount: 0, reviews: 0, newForks: 0 })).toMatchObject({ a: 'Her şey sakin', bars: [] });
  });

  it('ajanda: kalan süre, süren plan ve boş gün', () => {
    expect(calendarTile(now, base.events)).toMatchObject({ day: 22, short: 'Sal', a: 'Tasarım toplantısı', b: '16:00, 1 sa 20 dk sonra', line: '16:00 Tasarım toplantısı' });
    expect(calendarTile(new Date(2026, 11, 22, 16, 5).getTime(), base.events).b).toBe('16:00, sürüyor');
    expect(calendarTile(now, []).a).toBe('Bugün boş');
  });

  it('dolgular: biten iş payı, grafik ve sıcaklık yolu', () => {
    expect(doneShare(base.todos)).toBeCloseTo(1 / 3);
    expect(doneShare([])).toBe(0);
    expect(areaPath([5], 10, 10)).toBeNull();
    expect(areaPath([0, 100], 10, 10, 2)).toEqual({ line: 'M0.0 10.0L10.0 2.0', area: 'M0.0 10.0L10.0 2.0L10 10L0 10z' });
    expect(warmthPath(base.weather, 100, 54)).toMatch(/^M0\.0 .*z$/);
    expect(warmthPath({ ...base.weather!, hourly: [] }, 100, 54)).toBeNull();
  });

  it('kapalı modülün nedeni yazılır', () => {
    const on = { agents: true, music: true, system: true, today: true, agenda: true };
    const s = (modules: object, features: object) => ({ modules, features }) as unknown as Parameters<typeof missingTiles>[0];
    expect(missingTiles(s(on, { widgetWeather: true, weatherCity: 'İzmir', water: true }))).toEqual({});
    expect(Object.keys(missingTiles(s({}, {})))).toEqual(['ai', 'music', 'weather', 'water', 'system', 'todos', 'timer', 'calendar']);
    expect(missingTiles(undefined)).toEqual({});
  });
});

describe('dolguların üstünde yazı okunur', () => {
  const css = readFileSync('src/styles/base.css', 'utf8');
  const rgb = (name: string) => [1, 3, 5].map(i => parseInt(css.match(new RegExp(`${name}: (#[0-9a-f]{6})`))![1]!.slice(i, i + 2), 16));
  const lum = (c: number[]) => {
    const [r, g, b] = c.map(v => (v / 255 <= 0.04045 ? v / 255 / 12.92 : ((v / 255 + 0.055) / 1.055) ** 2.4)) as [number, number, number];
    return 0.2126 * r + 0.7152 * g + 0.0722 * b;
  };
  const mix = (a: number[], b: number[], t: number) => a.map((v, i) => v * t + b[i]! * (1 - t));
  const contrast = (a: number[], b: number[]) => (Math.max(lum(a), lum(b)) + 0.05) / (Math.min(lum(a), lum(b)) + 0.05);
  const tile = readFileSync('src/dock/DockTile.svelte', 'utf8');
  const alpha = (rule: string) => Number(tile.match(new RegExp(`\\.${rule} \\{[^}]*opacity: ([\\d.]+)`))![1]);
  it('su, grafik ve pay dolgusunda ≥ 4,5', () => {
    const card = rgb('--dock-card');
    for (const [name, color, a] of [['su', rgb('--dock-water'), alpha('level')], ['grafik', rgb('--text'), alpha('fill')], ['pay', rgb('--text'), alpha('part')]] as const)
      for (const ink of ['--text', '--text-2']) expect(contrast(rgb(ink), mix(color, card, a)), `${name} ${ink}`).toBeGreaterThanOrEqual(4.5);
  });
});
