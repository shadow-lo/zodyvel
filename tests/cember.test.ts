import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { applyChange, fillLive, type Item, type Live } from '../src/cember/live';
import { ringLook } from '../src/cember/look';
import { PROMPTS } from '../src/lib/cockpit';
import { PIXEL_TONES } from '../src/lib/pixel';
import { THEME_DEFS } from '../src/lib/theme';
import { defaultSettings } from '../src/lib/types';

describe('çember menü', () => {
  it('kapalı gelir', () => {
    expect(defaultSettings.features.ringMenu).toBe(false);
    expect(defaultSettings.shortcuts.ring).toBe('Alt+Q');
  });

  it('Piksel temasında Piksel, diğerlerinde Kara', () => {
    for (const { id } of THEME_DEFS) expect(ringLook({ layout: id }).theme, id).toBe(id === 'pixel' ? 'piksel' : 'kara');
  });

  it('Piksel rengi: Gümüş kendi dosyasından, diğerleri aynı değişkenlerle', () => {
    const own = readFileSync('src/ring/piksel.css', 'utf8');
    for (const { id } of PIXEL_TONES) {
      const names = Object.keys(ringLook({ layout: 'pixel', pixelTone: id }).vars);
      expect(names.length > 0, id).toBe(id !== 'silver');
      for (const name of names) expect(own, name).toContain(`${name}:`);
    }
  });

  it('istemler Bağlam sayfasındakilerle aynı', () => {
    const rust = readFileSync('src-tauri/src/cember/live.rs', 'utf8').match(/PROMPT_LIST: [\s\S]*?\];/)![0];
    expect([...rust.matchAll(/key\("[^"]*"\), key\("([^"]*)"\)/g)].map(m => m[1])).toEqual(PROMPTS.map(p => p.text));
  });

  it('penceresi yalnız okur ve seçer', () => {
    const { permissions } = JSON.parse(readFileSync('src-tauri/capabilities/cember.json', 'utf8')) as { permissions: string[] };
    const rest = permissions.filter(p => p.startsWith('allow-') && !p.startsWith('allow-cember-'));
    expect(rest).toEqual(['allow-get-settings', 'allow-lang-get']);
  });
});

describe('oturum, proje ve istem dilimleri', () => {
  const slice = (id: string, action?: string): Item => ({ id, name: id, note: '', icon: 'box', color: '#112233', action });
  const LIST = [slice('1-0', 'ask'), slice('1-1', 'sessions'), slice('1-2', 'projects'), slice('1-3')];
  const row = (id: string) => ({ id, name: id, note: 'Çalışıyor', icon: 'term', status: 'work' as const });
  const LIVE: Live = {
    turn: 5,
    categories: [
      { id: '1-1', note: '2 oturum çalışıyor', status: 'work', badge: null, items: [row('live-5-0'), row('live-5-1')] },
      { id: '1-2', note: 'Kayıtlı proje yok', status: null, badge: null, items: [] },
    ],
  };

  it('içerik gelmeden kategoriler boş, diğer öğeler olduğu gibi', () => {
    const items = fillLive(LIST, null);
    expect(items.map(i => i.items)).toEqual([undefined, [], [], undefined]);
    expect(items[0]).toBe(LIST[0]);
    const control = { ...LIST[0]!, action: 'control' };
    expect(fillLive([control], LIVE)[0]).toBe(control);
  });

  it('içerik kendi dilimine girer, rengini ondan alır; boş kategori nedenini yazar', () => {
    const items = fillLive(LIST, LIVE);
    expect(items[1]!.items!.map(i => [i.id, i.color])).toEqual([['live-5-0', '#112233'], ['live-5-1', '#112233']]);
    expect([items[2]!.note, items[2]!.items]).toEqual(['Kayıtlı proje yok', []]);
  });

  it('açıkken yalnız durum değişir: sıra ve sayı aynı', () => {
    const change = { turn: 5, slices: ['1-1'], note: '1 onay bekliyor', status: 'wait' as const, badge: 1, items: [['live-5-1', 'wait', 'Onay bekliyor'], ['live-5-0', null, 'Oturum kapandı'], ['live-5-9', 'work', '']] as [string, 'wait' | 'work' | null, string][] };
    const sessions = applyChange(LIVE, change)!.categories[0]!;
    expect(sessions.items.map(i => [i.id, i.status])).toEqual([['live-5-0', null], ['live-5-1', 'wait']]);
    expect([sessions.badge, sessions.status]).toEqual([1, 'wait']);
    expect(applyChange(LIVE, { ...change, turn: 4 })).toBe(LIVE);
    expect(applyChange(null, change)).toBeNull();
  });
});
