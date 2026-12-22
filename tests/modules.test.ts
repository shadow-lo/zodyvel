import { describe, expect, it } from 'vitest';
import { AI_MODULES, MODULE_GROUPS, MODULES, isOn, move, noAi, ordered, orderedTabs, setNoAi, setOn } from '../src/lib/modules';
import { TAB_IDS } from '../src/lib/tabs';
import { defaultSettings, type Settings } from '../src/lib/types';

const fresh = (): Settings => structuredClone(defaultSettings);

describe('modüller', () => {
  it('her modül bir grupta, kimlikler tek', () => {
    const ids = MODULES.map(m => m.id);
    expect(new Set(ids).size).toBe(ids.length);
    for (const m of MODULES) expect(MODULE_GROUPS.some(g => g.id === m.group)).toBe(true);
    for (const t of MODULES.flatMap(m => m.tabs)) expect(TAB_IDS).toContain(t);
  });

  it('aç/kapa ayara yazılır; Mail açılınca Kaynaklar da açılır', () => {
    const s = fresh();
    s.features.sources = false;
    setOn(s, 'mail', true);
    expect(s.features.sources && s.features.sourceMail).toBe(true);
    expect(isOn(s, 'mail')).toBe(true);
    setOn(s, 'music', false);
    expect(s.modules.music).toBe(false);
    setOn(s, 'shelf', false);
    expect(isOn(s, 'shelf')).toBe(false);
    setOn(s, 'water', false);
    expect(s.features.water).toBe(false);
  });

  it('AI kullanmıyorum: hepsini kapatır, geri alınca öncekini döndürür', () => {
    const s = fresh();
    setOn(s, 'brain', true);
    setOn(s, 'usage', false);
    setNoAi(s, true);
    expect(noAi(s)).toBe(true);
    for (const id of AI_MODULES) expect(isOn(s, id)).toBe(false);
    expect(isOn(s, 'music')).toBe(true);
    setNoAi(s, false);
    expect(noAi(s)).toBe(false);
    expect([isOn(s, 'agents'), isOn(s, 'brain'), isOn(s, 'zodyChat'), isOn(s, 'usage')]).toEqual([true, true, true, false]);
  });

  it('kayıt yoksa geri alınca varsayılan AI modülleri açılır', () => {
    const s = fresh();
    s.modules.noAi = true;
    for (const id of AI_MODULES) setOn(s, id, false);
    setNoAi(s, false);
    expect(isOn(s, 'agents') && isOn(s, 'zodyChat') && isOn(s, 'usage')).toBe(true);
    expect(isOn(s, 'brain')).toBe(false);
  });

  it('sıra: kayıtsız varsayılan, bilinmeyen kimlik yok sayılır, yeni modül sona', () => {
    expect(ordered(undefined).map(r => r.id)).toEqual(MODULES.map(r => r.id));
    const o = ordered(['agenda', 'yok', 'music']).map(r => r.id);
    expect(o.slice(0, 2)).toEqual(['agenda', 'music']);
    expect(o).toHaveLength(MODULES.length);
  });

  it('taşıma yalnız kendi grubunda; diğer gruplar yerinde', () => {
    const next = move(undefined, 'modes', 0);
    const gun = next.filter(id => MODULES.find(m => m.id === id)!.group === 'gunluk');
    expect(gun).toEqual(['modes', 'music', 'today', 'agenda', 'water', 'weather']);
    expect(next.filter(id => MODULES.find(m => m.id === id)!.group === 'ai')).toEqual(['agents', 'zodyChat', 'brain', 'usage']);
    expect(move(next, 'modes', 99).filter(id => MODULES.find(m => m.id === id)!.group === 'gunluk').at(-1)).toBe('modes');
  });

  it('sekme sırası modül sırasını izler, kalan sekmeler sonda', () => {
    const tabs = orderedTabs(move(undefined, 'agenda', 0), TAB_IDS);
    expect(tabs[0]).toBe('agenda');
    expect(new Set(tabs)).toEqual(new Set(TAB_IDS));
    expect(tabs.slice(-2)).toEqual(['clock', 'apps']);
  });
});
