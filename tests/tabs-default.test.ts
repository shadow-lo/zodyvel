// Sekmeler varsayılan tema (17.12.2026) ve Sekmeler'de alttaki sabitlenenler satırı.
import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { defaultSettings } from '../src/lib/types';

describe('Sekmeler varsayılan', () => {
  it('yeni kurulum Sekmeler ile ve geçiş yapılmış olarak açılır (Rust Appearance::default ile aynı)', () => {
    expect(defaultSettings.appearance.layout).toBe('tabs');
    expect(defaultSettings.appearance.tabsMigrated).toBe(true);
    const rs = readFileSync('src-tauri/src/settings.rs', 'utf8');
    expect(rs).toContain('layout: "tabs".into(), name: String::new(), glass: true, tabs_migrated: true');
  });
});

describe('Sekmeler: sabitlenenler çubukta', () => {
  it('uygulamalar üst çubuğun sağında; altta ayrı satır yok', () => {
    const shell = readFileSync('src/island/shell/shell.svelte.ts', 'utf8');
    expect(shell).toMatch(/pinApps = \$derived\(this\.flat && pinsOn\(data\.settings\.modules\) \? \(data\.settings\.apps \?\? \[\]\) : \[\]\)/);
    const stage = readFileSync('src/island/shell/IslandStage.svelte', 'utf8');
    expect(stage).toMatch(/<TabsBar[\s\S]*?apps=\{s\.pinApps\}/);
    expect(stage).not.toContain('PinRow');
    // Diğer temalar aynı listeyi üst çubukta gösterir.
    expect(stage).toContain("apps={t === 'apps' ? [] : r.barApps}");
  });
});
