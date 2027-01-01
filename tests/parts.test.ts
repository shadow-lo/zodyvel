// Modülün ada sekmesi ve widget'ı ayrı kapanır (src/lib/parts.ts; Rust eşi parts.rs).
import { describe, expect, it } from 'vitest';
import { missingTiles } from '../src/dock/tile-view';
import { isOn, setNoAi, setOn, widgetOnly } from '../src/lib/modules';
import { closedTabs, PARTS, partOn, setWidget, widgetFlag, widgetModules, widgetOn } from '../src/lib/parts';
import { defaultSettings, type Settings } from '../src/lib/types';
import { feedsOf } from '../src/start/model';
import { closed, opens } from '../src/widgets/rail/kinds';

function fresh(all = true): Settings {
  const s = structuredClone(defaultSettings) as Settings;
  s.modules.noAi = false;
  for (const id of PARTS) {
    delete s.modules[`${id}Widget`];
    setOn(s, id, all);
    delete s.modules[`${id}Widget`];
  }
  s.features.weatherCity = 'Ankara';
  s.features.localGit = true;
  return s;
}

describe('ada ve widget ayrı', () => {
  it('eski ayarda widget modülün hâlinde kalır', () => {
    for (const all of [true, false]) {
      const s = fresh(all);
      for (const id of PARTS) expect([id, partOn(s, id), widgetOn(s, id)]).toEqual([id, all, all]);
    }
  });

  it("adada kapatmak hiçbir modülün widget'ını kapatmaz, açmak ikisini de açar", () => {
    const s = fresh();
    for (const id of PARTS) {
      setOn(s, id, false);
      expect([id, isOn(s, id), widgetOn(s, id), widgetOnly(s, id)]).toEqual([id, false, true, 'on']);
    }
    expect(missingTiles(s)).toEqual({});
    expect(feedsOf(s)).toMatchObject({ ai: true, plans: true, todos: true, music: true, weather: true, usage: true, git: true, timer: true, system: true });
    expect([...closedTabs(s)].sort()).toEqual(['agenda', 'ai', 'github', 'meters', 'music', 'pc', 'todos']);
    expect(closed(widgetModules(s))).toEqual([]);
    for (const id of PARTS) {
      setWidget(s, id, false);
      expect([id, widgetOn(s, id), widgetOnly(s, id)]).toEqual([id, false, 'off']);
      setOn(s, id, true);
      expect([id, widgetOn(s, id), widgetOnly(s, id)]).toEqual([id, true, null]);
    }
    expect(closedTabs(s).size).toBe(0);
  });

  it("AI sekmesini kapatmak AI widget'ını kapatmaz; “AI kullanmıyorum” kapatır, seçim saklanır", () => {
    const s = fresh();
    s.features.drawerKind = 'ai';
    setOn(s, 'agents', false);
    expect([widgetOn(s, 'agents'), opens(s)]).toEqual([true, 'ai']);
    setNoAi(s, true);
    expect([widgetOn(s, 'agents'), widgetOn(s, 'usage'), widgetFlag(s, 'agents')]).toEqual([false, false, true]);
    expect([opens(s), widgetOnly(s, 'agents'), feedsOf(s).ai]).toEqual(['widgets', null, false]);
    expect(missingTiles(s)).toHaveProperty('ai');
    expect(widgetOn(s, 'music')).toBe(true);
    setNoAi(s, false);
    expect(widgetOn(s, 'agents')).toBe(true);
  });
});
