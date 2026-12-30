import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { SURFACES, THEME_DEFS, THEMES, themeOf, themeVars } from '../src/lib/theme';
import { defaultSettings } from '../src/lib/types';

const base = readFileSync(new URL('../src/styles/base.css', import.meta.url), 'utf8');

describe('tema', () => {
  it('seçilen tema ve zemin CSS değişkenlerine dönüşür', () => {
    expect(themeVars('okyanus', 'lacivert')).toMatchObject({ '--accent': '#4fa8ff', '--accent-2': '#5ee6d0', '--island': '#0a1020' });
  });

  it('bilinmeyen değer varsayılana döner (Gece, Siyah)', () => {
    expect(themeVars('neon', '???')).toMatchObject({ '--accent': THEMES[0]!.accent, '--island': SURFACES[0]!.island });
  });

  it('tema kaydı: Zody kök ve varsayılan, Saat ve Kokpit Zody\'den türer', () => {
    expect(THEME_DEFS[0]!.id).toBe('zody');
    expect(THEME_DEFS[0]!.extends).toBeUndefined();
    for (const d of THEME_DEFS.slice(1)) expect(d.extends).toBe(d.id === 'pixel' || d.id === 'sade' ? 'tabs' : 'zody');
    expect(THEME_DEFS.map(d => d.id)).toEqual(['zody', 'clock', 'cockpit', 'tabs', 'sade', 'pixel']);
    expect(themeOf('grid').id).toBe('zody');
  });

  it('düzen farkları tema tanımında: kod tema adına bakmaz', () => {
    expect([themeOf('zody').home, themeOf('clock').home, themeOf('cockpit').home]).toEqual([null, 'clock', 'cockpit']);
    expect([themeOf('zody').groups, themeOf('clock').groups, themeOf('cockpit').groups]).toEqual(['classic', 'classic', 'cockpit']);
    expect([themeOf('clock').tour, themeOf('cockpit').tour]).toEqual(['classic', 'cockpit']);
    // Ajan bağlama adımı yalnız kurulum listesinde: yeni kurulumun teması onu açmalı.
    expect([themeOf(defaultSettings.appearance.layout).tour, themeOf('tabs').tour, themeOf('pixel').tour]).toEqual(['list', 'list', 'list']);
  });

  it('Zody Dots yeri: B + A dokunuşları, türeyen temalara da geçer', () => {
    const dots = { kind: 'pulse', count: 5, rows: 2, blink: true, smile: true };
    expect(themeOf('zody').dots).toEqual(dots);
    expect(themeOf('clock').dots).toEqual(dots);
    expect(themeOf('cockpit').dots).toEqual(dots);
  });

  it("Zody'deki değer türeyen temaya geçer, yalnız fark yazılır; kullanıcının rengi her temada geçerli", () => {
    // Zody'nin token'ları base.css'te: tema farkı yoksa köke yalnız vurgu ve ada rengi yazılır.
    expect(Object.keys(themeVars('gece', 'siyah', 'cockpit')).sort()).toEqual(Object.keys(themeVars('gece', 'siyah', 'zody')).sort());
    expect(themeVars('orman', 'grafit', 'clock')).toMatchObject({ '--accent': '#4fcf86', '--island': '#17191f' });
  });

  it('tema farkı olarak yazılan her token base.css :root\'ta tanımlı (yazım hatası yok)', () => {
    const root = base.slice(base.indexOf(':root {'), base.indexOf('\n}', base.indexOf(':root {')));
    for (const d of THEME_DEFS) for (const name of Object.keys(d.tokens ?? {})) expect(root).toContain(`${name}:`);
    // Dots ve ortak token'lar kökte.
    for (const name of ['--dot-size', '--dot-on', '--dot-off', '--knob', '--on-green', '--r-s', '--stagger', '--spring']) expect(root).toContain(`${name}:`);
  });

  it('ortak keyframe\'ler base.css\'te', () => {
    for (const k of ['z-fade', 'z-roll', 'z-fill', 'z-open', 'z-spin', 'pop', 'frame-in', 'slide']) expect(base).toContain(`@keyframes ${k} {`);
  });

  it("kimlikler Rust'taki listeyle aynı", () => {
    expect(THEMES.map(t => t.id)).toEqual(['gece', 'okyanus', 'gunbatimi', 'orman', 'gul', 'grafit']);
    expect(SURFACES.map(s => s.id)).toEqual(['siyah', 'grafit', 'lacivert']);
  });
});

describe('Sade', () => {
  it('Sekmeler\'den türer: düz grup, cam, tur ve kullanıcının rengi aynı; farkı yalnız küçük boy', () => {
    const { id: _a, name: _b, note: _c, compact, ...sade } = themeOf('sade');
    const { id: _d, name: _e, note: _f, compact: big, ...tabs } = themeOf('tabs');
    expect(sade).toEqual(tabs);
    expect([compact, big]).toEqual([true, false]);
    expect(themeVars('orman', 'lacivert', 'sade')).toEqual(themeVars('orman', 'lacivert', 'tabs'));
  });
  it('küçük boy yalnız onda', () => {
    expect(THEME_DEFS.filter(d => themeOf(d.id).compact).map(d => d.id)).toEqual(['sade']);
  });
});
