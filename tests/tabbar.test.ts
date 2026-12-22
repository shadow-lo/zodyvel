import { describe, expect, it } from 'vitest';
import { barItems, currentItem, fit, flatTabs, ICON, itemName, MIN_GAP, nextItem, PIN_MIN, pinCount } from '../src/lib/tabbar';
import { step } from '../src/lib/island-machine';
import { themeOf } from '../src/lib/theme';
import type { Tab } from '../src/lib/tabs';

describe('T2 Sekmeler teması', () => {
  it('tema kaydında var, gruplar düz', () => {
    expect(themeOf('tabs').id).toBe('tabs');
    expect(themeOf('tabs').groups).toBe('flat');
    expect(themeOf('tabs').home).toBeNull();
  });

  it('AI her zaman ilk, gerisi Modüller sırasıyla', () => {
    const visible: Tab[] = ['ai', 'music', 'today', 'todos', 'agenda', 'mail', 'apps'];
    expect(flatTabs(['mail', 'agenda', 'music'], visible)).toEqual(['ai', 'mail', 'agenda', 'music', 'today', 'todos', 'apps']);
  });

  it('varsayılan sırada Zody sohbeti AI arkasında, elle sıra varsa o geçerli', () => {
    const visible: Tab[] = ['ai', 'music', 'mail', 'zody'];
    expect(flatTabs([], visible)).toEqual(['ai', 'zody', 'music', 'mail']);
    expect(flatTabs(undefined, ['music', 'zody'])).toEqual(['zody', 'music']);
    expect(flatTabs(['music', 'mail', 'agents', 'zodyChat'], visible)).toEqual(['ai', 'music', 'mail', 'zody']);
  });

  it('kapalı modülün sekmesi yok; AI kapalıyken ilk sekme sıradaki', () => {
    expect(flatTabs([], ['music', 'agenda', 'apps'])).toEqual(['music', 'agenda', 'apps']);
  });

  it('GitHub simgesi Modüller sırasındaki yerinde, kapalıysa yok', () => {
    const tabs: Tab[] = ['ai', 'music', 'mail', 'apps'];
    expect(barItems([], tabs, false)).toEqual(tabs);
    // Varsayılan sırada GitHub Mail'in hemen arkasında.
    expect(barItems([], tabs, true)).toEqual(['ai', 'music', 'mail', 'github', 'apps']);
    expect(barItems(['github', 'music'], tabs, true)).toEqual(['ai', 'github', 'music', 'mail', 'apps']);
  });

  it('sığarsa ara genişler, sığmazsa "…" çıkar', () => {
    expect(fit(5, 600)).toEqual({ shown: 5, more: false, gap: 10 });
    const tight = fit(14, 14 * ICON + 13 * MIN_GAP);
    expect(tight).toEqual({ shown: 14, more: false, gap: MIN_GAP });
    const over = fit(20, 400);
    expect(over.more).toBe(true);
    expect((over.shown + 1) * ICON + over.shown * MIN_GAP).toBeLessThanOrEqual(400);
    expect(fit(0, 100).shown).toBe(0);
  });

  it('sabit uygulamalar kalan yere sığar; yer darsa da ilk üçü durur', () => {
    expect(pinCount(2, 11, 600)).toBe(2);
    expect(pinCount(10, 5, 600)).toBe(10);
    expect(pinCount(10, 11, 500)).toBeLessThan(10);
    expect(pinCount(10, 16, 500)).toBe(PIN_MIN);
    expect(pinCount(0, 11, 600)).toBe(0);
  });

  it('seçili sekmenin kısa adı; kısası yoksa sekmenin kendi adı', () => {
    expect(itemName('music', 'Müzik ve kontroller')).toBe('Müzik');
    expect(itemName('agenda', 'Ajanda')).toBe('Ajanda');
  });

  it('sırayla geçiş sarar', () => {
    const items = ['ai', 'music', 'github'] as const;
    expect(nextItem(items, 'github', 1)).toBe('ai');
    expect(nextItem(items, 'ai', -1)).toBe('github');
    expect(nextItem(items, 'mail', 1)).toBe('ai');
    expect(nextItem([], 'ai', 1)).toBeNull();
  });

  it('GitHub kaynağı açıkken GitHub simgesi seçili', () => {
    expect(currentItem('ai', 'github')).toBe('github');
    expect(currentItem('ai', null)).toBe('ai');
  });

  it('düz temada mini yok: AI üzerine gelince doğrudan panel', () => {
    expect(step({ level: 0, tab: 'ai' }, { type: 'hover', tab: 'ai' }, true)).toEqual({ level: 2, tab: 'ai' });
    expect(step({ level: 0, tab: 'ai' }, { type: 'hover', tab: 'ai' })).toEqual({ level: 1, tab: 'ai' });
    expect(step({ level: 2, tab: 'music' }, { type: 'tab', tab: 'ai' }, true)).toEqual({ level: 2, tab: 'ai' });
    expect(step({ level: 2, tab: 'ai' }, { type: 'shrink' }, true).level).toBe(2);
    // Arama ve yazma sahnesi kendi seviyesinde kalır; yazmadan geri dönünce panel.
    expect(step({ level: 2, tab: 'ai' }, { type: 'search' }, true)).toEqual({ level: 1, tab: 'ai', search: true });
    expect(step({ level: 1, tab: 'ai', write: true }, { type: 'back' }, true)).toEqual({ level: 2, tab: 'ai' });
  });
});
