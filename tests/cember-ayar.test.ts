import { describe, expect, it } from 'vitest';
import { ringLook } from '../src/cember/look';
import { angle, MAX_ITEMS, MAX_SUB } from '../src/ring/geometry';
import { aim, dropped, entryOf, find, fit, full, holds, icons, lift, newGroup, nodeOf, patch, shift, shown, tooFew, under, without, type Drag, type Node, type NodeKind, type Source } from '../src/settings/cember/model';

let n = 0;
const src = (kind: NodeKind, name: string, items: Source[] | null = null): Source => ({ key: `k${n}`, same: n++, kind, name, note: '', icon: 'box', color: '#112233', drawn: false, closed: false, items });
const make = (kind: NodeKind, name: string, items?: Source[]) => nodeOf(src(kind, name, items ?? null));
const names = (list: readonly Node[]) => list.map(x => (x.items ? `${x.name}(${x.items.map(s => s.name)})` : x.name)).join(' ');
const ring = () => [make('action', 'a'), make('auto', 'o'), make('app', 'b'), make('app', 'c'), make('group', 'G', [src('app', 'x'), src('app', 'y')])];
/** Listedeki `i`. dilimin ortası; `off`: dilim boyunun kesri kadar yana. */
const mid = (i: number, count: number, off = 0, r = 135) => [Math.cos(angle(i + off, count)) * r, Math.sin(angle(i + off, count)) * r] as const;
const to = (d: Drag, at: readonly [number, number]): Drag => ({ ...d, ...aim(d, ...at) });

describe('çember düzenleyicisi: liste', () => {
  it('işlemler eski listeyi değiştirmez', () => {
    const list = ring();
    const before = names(list);
    patch(list, list[4]!.items![0]!.id, { name: 'z' });
    without(list, list[4]!.items![0]!.id);
    shift(list, list[0]!.id, 1);
    expect(names(list)).toBe(before);
  });

  it('hazır kategori, klasörleri bir kategoride duruyorsa zaten eklenmiştir', () => {
    const [x, y] = [src('folder', 'x'), src('folder', 'y')];
    const ready = src('group', 'Dosyalar', [x, y]);
    const list = [...ring(), nodeOf(src('group', 'Benim', [y, src('web', 'w'), x]))];
    expect(holds(list, ready)).toBe(true);
    expect(holds([make('folder', 'x'), nodeOf(src('group', 'Yarım', [x]))], ready)).toBe(false);
    expect(holds(list, src('group', 'Boş', []))).toBe(false);
    expect(holds([nodeOf(x)], x)).toBe(true);
  });

  it('ilk halka döner, kategorinin içi dönmez', () => {
    const list = ring();
    expect(names(shift(list, list[0]!.id, -1)!)).toBe('o b c G(x,y) a');
    expect(names(shift(list, list[4]!.items![0]!.id, 1)!)).toBe('a o b c G(y,x)');
    expect(shift(list, list[4]!.items![0]!.id, -1)).toBeNull();
  });

  it('en az dört dolu öğe kalır; boş kategori sayılmaz', () => {
    const list = ring().slice(1);
    expect(full([...list, newGroup('Yeni', '#112233')])).toBe(4);
    expect(tooFew(list, without(list, list[0]!.id))).toBe(true);
    expect(tooFew(list, [...list, newGroup('Yeni', '#112233')])).toBe(false);
    // Son öğesi çıkan kategori de menüden düşer.
    const one = without(list, list[3]!.items![0]!.id);
    expect(tooFew(one, without(one, list[3]!.items![1]!.id))).toBe(true);
  });

  it('kaydedilen biçimde yalnız anahtar ve görünüş var', () => {
    const e = entryOf(ring()[4]!);
    expect(Object.keys(e).sort()).toEqual(['color', 'drawn', 'icon', 'items', 'key', 'name']);
    expect(e.items!.length).toBe(2);
  });

  it('seçili simge her zaman seçeneklerde', () => {
    expect(icons('pulse', 14)).toHaveLength(14);
    expect(icons('pulse', 14)).toContain('pulse');
    expect(icons('folder', 14)[0]).toBe('folder');
  });
});

describe('çember düzenleyicisi: sürükleme', () => {
  it('başka dilimin üstüne gelince oraya geçer; bırakılmadan liste değişmez', () => {
    const list = ring();
    const d = to(lift(list, list[0]!, true, null), mid(2, 5));
    expect(names(shown(d))).toBe('o b a c G(x,y)');
    expect(names(dropped(list, d))).toBe('o b a c G(x,y)');
    expect(dropped(list, lift(list, list[0]!, true, null))).toBe(list);
  });

  it('kategorinin ortası içine alır, uzak kenarı sıralar', () => {
    const list = ring();
    const d = lift(list, list[2]!, true, null);
    const into = to(d, mid(4, 5));
    expect(into.into).toBe(list[4]!.id);
    expect(names(dropped(list, into))).toBe('a o c G(x,y,b)');
    const past = to(d, mid(4, 5, 0.4));
    expect(past.into).toBeNull();
    expect(names(dropped(list, past))).toBe('a o c G(x,y) b');
  });

  it('kategori ve kendi dolan dilim kategoriye girmez, dolu kategori de almaz', () => {
    const list = ring();
    expect(to(lift(list, list[1]!, true, null), mid(4, 5)).into).toBeNull();
    const packed = [...list.slice(0, 4), make('group', 'D', Array.from({ length: MAX_SUB }, (_, i) => src('app', `s${i}`)))];
    expect(to(lift(packed, packed[2]!, true, null), mid(4, 5)).into).toBeNull();
  });

  it('halkanın dışına bırakılan çıkar, yandan gelen eklenmez; ortada yer değişmez', () => {
    const list = ring();
    const own = to(lift(list, list[0]!, true, null), [500, 0]);
    expect(names(dropped(list, own))).toBe('o b c G(x,y)');
    const fresh = lift(list, make('web', 'w'), false, null);
    expect(dropped(list, to(fresh, [500, 0]))).toBe(list);
    const moved = to(lift(list, list[0]!, true, null), mid(2, 5));
    expect(to(moved, [0, 0]).at).toEqual(moved.at);
  });

  it('dolu halkaya yeni öğe girmez ama sıralama ve kategori çalışır', () => {
    const list = [...Array.from({ length: MAX_ITEMS - 1 }, (_, i) => make('app', `${i}`)), make('group', 'G', [src('app', 'x')])];
    const fresh = lift(list, make('web', 'w'), false, null);
    expect(to(fresh, mid(2, MAX_ITEMS)).at).toBeNull();
    expect(to(fresh, mid(MAX_ITEMS - 1, MAX_ITEMS)).into).toBe(list.at(-1)!.id);
    expect(to(lift(list, list[0]!, true, null), mid(3, MAX_ITEMS)).at).toEqual({ parent: null, index: 3 });
  });

  it('açık kategorinin halkasında sıralar ve oradan ilk halkaya çıkarır', () => {
    const list = ring();
    const G = list[4]!;
    const d = lift(list, G.items![0]!, true, G.id);
    const swap = to(d, mid(4, 5, 0.2, 244));
    expect(names(dropped(list, swap))).toBe('a o b c G(y,x)');
    expect(names(dropped(list, to(d, mid(1, 5))))).toBe('a x o b c G(y)');
  });

  it('imleç açık kategorinin halkasındaki dilimi bulur', () => {
    const list = ring();
    const u = under(...mid(4, 5, -0.2, 244), list, list[4]!.id);
    expect(u).toMatchObject({ in: 'group', index: 0, exact: true });
    expect(under(...mid(1, 5, 0, 244), list, list[4]!.id)).toBeNull();
    expect(find(list, list[4]!.items![1]!.id)).toMatchObject({ index: 1, parent: { name: 'G' } });
  });

  it('halka her açık kategoride sahneye sığar', () => {
    for (let index = 0; index < 10; index++) {
      const f = fit(517, 404, 10, { index, count: 8 });
      expect(f.scale).toBeGreaterThan(0.6);
      // İlk halka hep görünür.
      for (const edge of [f.x - 195 * f.scale, f.y - 195 * f.scale]) expect(edge).toBeGreaterThanOrEqual(0);
      expect(f.x + 195 * f.scale).toBeLessThanOrEqual(517);
      expect(f.y + 195 * f.scale).toBeLessThanOrEqual(404);
    }
  });
});

it('seçilen tema Zodyvel temasının önüne geçer', () => {
  expect(ringLook({ layout: 'pixel', ringTheme: 'kara' }).theme).toBe('kara');
  expect(ringLook({ layout: 'tabs', ringTheme: 'piksel' }).theme).toBe('piksel');
  expect(ringLook({ layout: 'pixel', ringTheme: 'same' }).theme).toBe('piksel');
});
