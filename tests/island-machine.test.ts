import { describe, expect, it } from 'vitest';
import { initial, leaveDelay, step, type IslandState } from '../src/lib/island-machine';
import { COMPACT_TABS, TABS } from '../src/lib/tabs';

const at = (level: IslandState['level'], tab: IslandState['tab'] = 'ai'): IslandState => ({ level, tab });

describe('ada seviyeleri', () => {
  it('üzerine gelince mini AI açılır, ortaya tıklayınca ayrıntı', () => {
    let s = step(initial, { type: 'hover', tab: 'ai' });
    expect(s).toEqual(at(1, 'ai'));
    s = step(s, { type: 'open' });
    expect(s).toEqual(at(2, 'ai'));
    expect(step(s, { type: 'open' })).toEqual(s);
  });

  it('K11: sabit sekmeler minisiz, doğrudan tek ekran (seviye 2) açılır', () => {
    for (const tab of ['music', 'today', 'pc', 'shelf', 'zody', 'clock'] as const) {
      expect(step(initial, { type: 'hover', tab })).toEqual(at(2, tab));
      expect(step(initial, { type: 'tab', tab })).toEqual(at(2, tab));
      expect(step(initial, { type: 'toggle', tab })).toEqual(at(2, tab));
      expect(step(at(1, 'ai'), { type: 'tab', tab })).toEqual(at(2, tab));
      // Basınca büyüme ya da geri küçülme yok.
      expect(step(at(2, tab), { type: 'open' })).toEqual(at(2, tab));
      expect(step(at(2, tab), { type: 'shrink' })).toEqual(at(2, tab));
    }
  });

  it('açıkken üzerine gelmek bölümü değiştirmez', () => {
    expect(step(at(2, 'pc'), { type: 'hover', tab: 'music' })).toEqual(at(2, 'pc'));
  });

  it('AI sekmesi kendi seviyesini korur; sabit ekrandan ya da şeritten gelince mini açar', () => {
    expect(step(at(2, 'music'), { type: 'tab', tab: 'ai' })).toEqual(at(1, 'ai'));
    expect(step(at(2, 'ai'), { type: 'tab', tab: 'ai' })).toEqual(at(2, 'ai'));
    expect(step(at(1, 'ai'), { type: 'tab', tab: 'ai' })).toEqual(at(1, 'ai'));
    expect(step(initial, { type: 'tab', tab: 'ai' })).toEqual(at(1, 'ai'));
  });

  it('şeritteyken açma ve geri bir şey yapmaz', () => {
    expect(step(initial, { type: 'open' })).toEqual(initial);
    expect(step(initial, { type: 'shrink' })).toEqual(initial);
  });

  it('ayrıntıdaki geri miniye döner, minide bir şey yapmaz', () => {
    expect(step(at(2, 'ai'), { type: 'shrink' })).toEqual(at(1, 'ai'));
    expect(step(at(1, 'ai'), { type: 'shrink' })).toEqual(at(1, 'ai'));
  });

  it('fare uzaklaşınca veya dışarı tıklanınca kapanır; bölüm hatırlanır', () => {
    expect(step(at(2, 'pc'), { type: 'leave' })).toEqual(at(0, 'pc'));
    expect(step(at(2, 'music'), { type: 'outside' })).toEqual(at(0, 'music'));
  });

  it('kapalıyken gelen onay adayı açmaz (çentik bildirimi); açıkken AI bölümüne geçer', () => {
    expect(step(at(0, 'music'), { type: 'attention' })).toEqual(at(0, 'music'));
    expect(step(at(2, 'pc'), { type: 'attention' })).toEqual(at(2, 'ai'));
    expect(step(at(2, 'music'), { type: 'attention' })).toEqual(at(2, 'ai'));
  });

  it('kısayol kapalıyken mini açar, açıkken küçültür', () => {
    expect(step(initial, { type: 'toggle', tab: 'ai' })).toEqual(at(1, 'ai'));
    expect(step(at(2, 'ai'), { type: 'toggle', tab: 'music' })).toEqual(at(0));
  });

  it('gizlenince kapanır', () => {
    expect(step(at(2, 'ai'), { type: 'hide' })).toEqual(at(0));
  });

  it('ayrıntı ekranı uzaklaşmaya daha toleranslıdır', () => {
    expect(leaveDelay(1)).toBeLessThan(leaveDelay(2));
  });
});

describe('yazma sahnesi', () => {
  const w: IslandState = { level: 1, tab: 'ai', write: true };

  it('her yerden mini AI üstünde açılır', () => {
    expect(step(initial, { type: 'write' })).toEqual(w);
    expect(step(at(2, 'music'), { type: 'write' })).toEqual(w);
  });

  it('fare uzaklaşınca, geri dönüşte ya da yeni onayda yerinde kalır', () => {
    for (const input of [{ type: 'leave' }, { type: 'shrink' }, { type: 'attention' }, { type: 'hover', tab: 'music' }] as const) {
      expect(step(w, input)).toEqual(w);
    }
  });

  it('Esc ve ‹ mini AI ya döner; dışarı tıklama ve kısayol kapatır', () => {
    expect(step(w, { type: 'escape' })).toEqual(at(1));
    expect(step(w, { type: 'back' })).toEqual(at(1));
    expect(step(w, { type: 'outside' })).toEqual(at(0));
    expect(step(w, { type: 'write' })).toEqual(at(0));
    expect(step(w, { type: 'toggle', tab: 'ai' })).toEqual(at(0));
  });

  it('bölüm seçimi ve ayrıntı sahneden çıkar', () => {
    expect(step(w, { type: 'tab', tab: 'today' })).toEqual(at(2, 'today'));
    expect(step(w, { type: 'open' })).toEqual(at(2));
  });

  it('sahne dışında geri dönüş bir şey yapmaz', () => {
    expect(step(at(1), { type: 'back' })).toEqual(at(1));
  });
});

describe('arama çubuğu (F6)', () => {
  const bar: IslandState = { level: 1, tab: 'ai', search: true };
  it('kısayol her durumdan çubuğu açar, ikinci basış kapatır', () => {
    expect(step(initial, { type: 'search' })).toEqual(bar);
    expect(step(at(2, 'music'), { type: 'search' })).toEqual(bar);
    expect(step({ level: 1, tab: 'ai', write: true }, { type: 'search' })).toEqual(bar);
    expect(step(bar, { type: 'search' })).toEqual(at(0, 'ai'));
  });

  it('fare uzaklaşınca kapanmaz; Esc, geri ve dışarı tıklama kapatır', () => {
    for (const type of ['leave', 'shrink', 'attention', 'open'] as const) expect(step(bar, { type })).toEqual(bar);
    expect(step(bar, { type: 'hover', tab: 'music' })).toEqual(bar);
    for (const type of ['escape', 'back', 'outside', 'hide'] as const) expect(step(bar, { type })).toEqual(at(0, 'ai'));
    expect(step(bar, { type: 'toggle', tab: 'ai' })).toEqual(at(0, 'ai'));
  });

  it('sekme seçilirse o bölüm, yazma kısayolu yazma sahnesi', () => {
    expect(step(bar, { type: 'tab', tab: 'music' })).toEqual(at(2, 'music'));
    expect(step(bar, { type: 'write' })).toEqual({ level: 1, tab: 'ai', write: true });
  });
});

describe('Kokpit minisi (K3)', () => {
  const closed: IslandState = { level: 0, tab: 'cockpit' };
  it('üzerine gelince mini, tıklayınca tam ana ekran', () => {
    const mini = step(closed, { type: 'hover', tab: 'cockpit' });
    expect(mini).toEqual({ level: 1, tab: 'cockpit' });
    expect(step(mini, { type: 'open' })).toEqual({ level: 2, tab: 'cockpit' });
  });
  it('açık adada Kokpit sayfası seçilince tam ana ekran, şeritten mini', () => {
    expect(step({ level: 1, tab: 'cockpit' }, { type: 'tab', tab: 'cockpit' })).toEqual({ level: 2, tab: 'cockpit' });
    expect(step({ level: 2, tab: 'music' }, { type: 'tab', tab: 'cockpit' })).toEqual({ level: 2, tab: 'cockpit' });
    expect(step({ level: 2, tab: 'ai' }, { type: 'tab', tab: 'cockpit' })).toEqual({ level: 2, tab: 'cockpit' });
    expect(step(closed, { type: 'tab', tab: 'cockpit' })).toEqual({ level: 1, tab: 'cockpit' });
  });
  it('miniden başka sayfaya tek tık', () => {
    expect(step({ level: 1, tab: 'cockpit' }, { type: 'tab', tab: 'music' })).toEqual({ level: 2, tab: 'music' });
  });
  it('onay gelince Kokpit minisi (AI sayfasına atlamaz); kapalıyken çentik bildirimi', () => {
    expect(step({ level: 2, tab: 'music' }, { type: 'attention', tab: 'cockpit' })).toEqual({ level: 1, tab: 'cockpit' });
    expect(step({ level: 2, tab: 'cockpit' }, { type: 'attention', tab: 'cockpit' })).toEqual({ level: 1, tab: 'cockpit' });
    expect(step(closed, { type: 'attention', tab: 'cockpit' })).toEqual(closed);
    expect(step({ level: 2, tab: 'music' }, { type: 'attention' })).toEqual({ level: 2, tab: 'ai' });
  });
});

describe('Sekmeler › Karşılama Ekranı', () => {
  const closed: IslandState = { level: 0, tab: 'ai' };
  it('kapalıyken (AI Yöneticisi) AI sekmesi doğrudan panel', () => {
    expect(step(closed, { type: 'hover', tab: 'ai' }, true)).toEqual({ level: 2, tab: 'ai' });
  });
  it('açıkken AI sekmesi önce karşılama (mini), tıklayınca ayrıntı, AI simgesi geri karşılamaya', () => {
    const hello = step(closed, { type: 'hover', tab: 'ai' }, true, true);
    expect(hello).toEqual({ level: 1, tab: 'ai' });
    const detail = step(hello, { type: 'open' }, true, true);
    expect(detail).toEqual({ level: 2, tab: 'ai' });
    expect(step(detail, { type: 'shrink' }, true, true)).toEqual({ level: 1, tab: 'ai' });
  });
  it('diğer sekmeler sabit kalır; sabit sekmeden AI karşılamaya iner', () => {
    expect(step({ level: 1, tab: 'ai' }, { type: 'tab', tab: 'music' }, true, true)).toEqual({ level: 2, tab: 'music' });
    expect(step({ level: 2, tab: 'music' }, { type: 'tab', tab: 'ai' }, true, true)).toEqual({ level: 1, tab: 'ai' });
  });
});

describe('Sade (küçük tema)', () => {
  const closed: IslandState = { level: 0, tab: 'ai' };
  const small = { big: [] };
  const big = { big: ['ai' as const] };
  it('bütün sekmeler küçük açılır; tıklamak büyütmez', () => {
    for (const { id } of [...TABS, ...COMPACT_TABS]) {
      expect(step(closed, { type: 'hover', tab: id }, true, false, small), id).toEqual({ level: 1, tab: id });
      expect(step({ level: 1, tab: 'ai' }, { type: 'tab', tab: id }, true, false, small), id).toEqual({ level: 1, tab: id });
      expect(step({ level: 1, tab: id }, { type: 'open' }, true, false, small), id).toEqual({ level: 1, tab: id });
    }
  });
  it('sığmayan istek büyütür, cevaplanınca küçülür', () => {
    const music: IslandState = { level: 1, tab: 'music' };
    const asked = step(music, { type: 'attention' }, true, false, big);
    expect(asked).toEqual({ level: 2, tab: 'ai' });
    expect(step(asked, { type: 'fit' }, true, false, small)).toEqual({ level: 1, tab: 'ai' });
    expect(step({ level: 1, tab: 'ai' }, { type: 'fit' }, true, false, big)).toEqual({ level: 2, tab: 'ai' });
    expect(step(closed, { type: 'hover', tab: 'ai' }, true, false, big)).toEqual({ level: 2, tab: 'ai' });
    // Beklerken başka sekmeye geçilebilir; ada kendiliğinden açılmaz.
    expect(step(asked, { type: 'tab', tab: 'music' }, true, false, big)).toEqual(music);
    expect(step(closed, { type: 'fit' }, true, false, big)).toEqual(closed);
  });
  it('yazma ve arama kendi seviyesinde kalır', () => {
    expect(step(closed, { type: 'search' }, true, false, big)).toEqual({ level: 1, tab: 'ai', search: true });
    expect(step({ level: 1, tab: 'ai', write: true }, { type: 'fit' }, true, false, big)).toEqual({ level: 1, tab: 'ai', write: true });
  });
  it('Sekmeler\'in adımları değişmez', () => {
    expect(step(closed, { type: 'hover', tab: 'music' }, true)).toEqual({ level: 2, tab: 'music' });
    expect(step({ level: 2, tab: 'ai' }, { type: 'fit' }, true)).toEqual({ level: 2, tab: 'ai' });
  });
});

describe('profil şeridi', () => {
  const strip: IslandState = { level: 1, tab: 'ai', profiles: true };
  it('her durumdan açılır, fare uzaklaşınca kapanmaz, kısayol yeniden gelince durum değişmez', () => {
    for (const from of [initial, at(2, 'music'), { level: 1, tab: 'ai', write: true } as IslandState, { level: 1, tab: 'ai', search: true } as IslandState])
      expect(step(from, { type: 'profiles' }, true)).toEqual(strip);
    expect(step(strip, { type: 'leave' }, true)).toBe(strip);
    expect(step(strip, { type: 'profiles' }, true)).toBe(strip);
    expect(step(strip, { type: 'fit' }, true, false, { big: ['ai'] })).toBe(strip);
  });
  it('Esc ve dışarı tıklama adayı kapatır; arama ve sekme onun yerini alır', () => {
    for (const type of ['escape', 'outside', 'back', 'hide'] as const) expect(step(strip, { type }, true)).toEqual(at(0, 'ai'));
    expect(step(strip, { type: 'search' })).toEqual({ level: 1, tab: 'ai', search: true });
    expect(step(strip, { type: 'tab', tab: 'music' })).toEqual(at(2, 'music'));
  });
});
