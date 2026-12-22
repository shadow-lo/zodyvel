import { describe, expect, it } from 'vitest';
import { arrange, DRAWER_WIDTH, heightOf, keep, panelTop, sized, soloHeight, stretch } from '../src/widgets/drawer-layout';
import type { Box, Place } from '../src/widgets/layout';
import { WIDGET_IDS } from '../src/widgets/model';

const clash = (a: Box, b: Box) => a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h;
function sound(places: readonly Place[]): void {
  for (const a of places) {
    expect(a.x >= 0 && a.x + a.w <= DRAWER_WIDTH && a.y >= 0, a.id).toBe(true);
    for (const b of places) if (a !== b) expect(clash(a, b), `${a.id} / ${b.id}`).toBe(false);
  }
}
const at = (id: Place['id'], x: number, y: number, w = 176, h = 176): Place => ({ id, screen: 'drawer', x, y, w, h });

describe('çekmecenin ekrandaki yeri', () => {
  const v = { center: 400, top: 18, bottom: 854 };
  it('çentiğin ortasına hizalanır, sınırlardan taşmaz', () => {
    expect(panelTop(v, 200)).toBe(300);
    expect(panelTop({ ...v, center: 60 }, 200)).toBe(18);
    expect(panelTop({ ...v, center: 850 }, 200)).toBe(654);
    // Aralıktan uzun panel üstten başlar.
    expect(panelTop(v, 2000)).toBe(18);
  });
  it('tek widget alçak ekranda küçülür', () => {
    expect([soloHeight('todos', v), soloHeight('water', v)]).toEqual([330, 168]);
    expect(soloHeight('todos', { top: 18, bottom: 300 })).toBe(258);
  });
});

describe('çekmece yerleşimi', () => {
  it('boş kayıtla hepsi dizilir, küçük kareler yan yana gelir', () => {
    const all = arrange(WIDGET_IDS, []);
    expect(all.map(p => p.id)).toEqual([...WIDGET_IDS]);
    sound(all);
    const [clock, timer] = arrange(['clock', 'timer'], []);
    expect([clock!.x, clock!.y, timer!.x, timer!.y]).toEqual([0, 0, 192, 0]);
    // Aradaki delik dolar ve kaydedilince yer değişmez.
    const gap = arrange(['clock', 'music', 'water'], []);
    expect(gap.map(p => [p.x, p.y])).toEqual([[0, 0], [0, 192], [192, 0]]);
    expect(arrange(['clock', 'music', 'water'], gap)).toEqual(gap);
  });

  it('boşluk kalmaz: kart kaldırılınca alttaki yukarı gelir', () => {
    const saved = [at('clock', 0, 0), at('music', 0, 192, 368), at('timer', 0, 384)];
    const left = arrange(['clock', 'timer'], saved);
    expect(left.find(p => p.id === 'timer')!.y).toBe(192);
    expect(heightOf(left)).toBe(368);
  });

  it('tutulan kart yeni yerine oturur, öteki yer açar', () => {
    const saved = [at('music', 0, 0, 368), at('note', 0, 192, 368)];
    const up = arrange(['music', 'note'], saved, { id: 'note', box: { x: 0, y: 40, w: 368, h: 176 } });
    expect(up.map(p => p.y)).toEqual([192, 0]);
    const still = arrange(['music', 'note'], saved, { id: 'note', box: { x: 0, y: 150, w: 368, h: 176 } });
    expect(still.map(p => p.y)).toEqual([0, 192]);
    const down = arrange(['music', 'note'], saved, { id: 'music', box: { x: 0, y: 300, w: 368, h: 176 } });
    expect(down.map(p => p.y)).toEqual([192, 0]);
  });

  it('yana taşınınca ve boyutlanınca taşmaz, ızgarada kalır', () => {
    const saved = [at('clock', 0, 0), at('timer', 192, 0)];
    sound(arrange(['clock', 'timer'], saved, { id: 'clock', box: { x: 900, y: 10, w: 176, h: 176 } }));
    const wide = stretch('clock', saved[0]!, 'e', 1000, 0);
    expect([wide.x, wide.w]).toEqual([0, DRAWER_WIDTH]);
    const small = stretch('clock', saved[0]!, 'se', -900, -900);
    expect([small.w, small.h]).toEqual([112, 96]);
    sound(arrange(['clock', 'timer'], saved, { id: 'clock', box: wide }));
    expect(sized(saved[1]!, 'm')).toMatchObject({ x: 0, w: 368, h: 176 });
  });

  it('listeden çıkan widget yerini hatırlar', () => {
    const saved = [at('clock', 0, 0), at('timer', 192, 0, 176, 240)];
    expect(keep(saved, arrange(['clock'], saved)).find(p => p.id === 'timer')!.h).toBe(240);
  });
});
