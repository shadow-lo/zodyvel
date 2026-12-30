import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { digits, faceRows, hatPaths, hatRows, iconPath, iconRows, led, markPath, PIXEL_ICONS, PIXEL_TABS, PIXEL_TONES, pixelMood, pixelToneById, toneVars, zodyPaths } from '../src/lib/pixel';
import { agentColor } from '../src/lib/format';
import { TILE_COLORS } from '../src/lib/sources';
import { barItems, flatTabs } from '../src/lib/tabbar';
import { TABS } from '../src/lib/tabs';
import { applyTheme, themeOf, themeVars } from '../src/lib/theme';
import { defaultSettings, type ZodyMood } from '../src/lib/types';
import { CARD, CARD_LIGHTS, cardCells, groundCells } from '../src/island/pixel-ground';

const MOODS: ZodyMood[] = ['idle', 'working', 'attention', 'done', 'error', 'music', 'sleep'];
const read = (path: string) => readFileSync(new URL(`../${path}`, import.meta.url), 'utf8');

describe('Piksel renkleri', () => {
  it('kayıtlar tam, kimlikler Rust listesiyle ve varsayılanla aynı', () => {
    const rust = /const PIXEL_TONES: \[&str; \d+\] = \[([^\]]+)\]/.exec(read('src-tauri/src/settings.rs'))![1]!;
    expect(PIXEL_TONES.map(t => t.id)).toEqual([...rust.matchAll(/"([^"]+)"/g)].map(m => m[1]));
    expect(defaultSettings.appearance.pixelTone).toBe(PIXEL_TONES[0]!.id);
    for (const t of PIXEL_TONES) {
      for (const c of [t.accent, t.accentSoft, t.accent2, t.onAccent, t.hi, t.hi2, ...t.sky]) expect(c).toMatch(/^#[0-9a-f]{6}$/);
      for (const c of [t.glow, t.haze, t.dot]) expect(c).toMatch(/^\d+ \d+ \d+$/);
      expect(t.name && t.note).toBeTruthy();
    }
    expect(pixelToneById('neon').id).toBe('silver');
    expect(pixelToneById(undefined).id).toBe('silver');
  });

  it('tema rengi kullanıcı renginin önüne geçer; ada siyah kalır', () => {
    expect(themeVars('orman', 'lacivert', 'pixel', 'candy')).toEqual(toneVars(PIXEL_TONES[1]!));
    expect(themeVars('orman', 'lacivert', 'pixel')).toMatchObject({ '--accent': PIXEL_TONES[0]!.accent, '--island': '#000' });
  });

  it('başka temaya dönünce kullanıcı rengi gelir, Piksel değişkeni kalmaz', () => {
    const style = new Map<string, string>();
    const root = { dataset: {} as Record<string, string>, style: { setProperty: (k: string, v: string) => void style.set(k, v), removeProperty: (k: string) => void style.delete(k) } };
    const before = Object.getOwnPropertyDescriptor(globalThis, 'document');
    Object.defineProperty(globalThis, 'document', { value: { documentElement: root }, configurable: true });
    try {
      applyTheme('orman', 'grafit', 'pixel', 'candy');
      expect(root.dataset).toEqual({ theme: 'pixel', surface: 'siyah' });
      expect(style.get('--px-glow')).toBe(PIXEL_TONES[1]!.glow);
      applyTheme('orman', 'grafit', 'tabs', 'candy');
      expect(root.dataset).toEqual({ theme: 'tabs', surface: 'grafit' });
      expect(Object.fromEntries(style)).toEqual(themeVars('orman', 'grafit', 'tabs'));
    } finally {
      if (before) Object.defineProperty(globalThis, 'document', before);
      else delete (globalThis as { document?: unknown }).document;
    }
  });
});

describe('Piksel haritaları', () => {
  it('simgelerin satırları eşit uzunlukta (7 ya da 11 kare), en çok ızgara kadar satır', () => {
    for (const name of PIXEL_ICONS) {
      const map = iconRows(name);
      const n = map[0]!.length;
      expect([7, 11], name).toContain(n);
      expect(map.length, name).toBeLessThanOrEqual(n);
      for (const row of map) expect(row, name).toMatch(new RegExp(`^[.#]{${n}}$`));
      expect(iconPath(name).n).toBe(n);
      expect(iconPath(name)).toBe(iconPath(name));
    }
  });

  it('Sekmeler düzenindeki her sekmenin simgesi var', () => {
    const flat = TABS.map(t => t.id).filter(id => !['clock', 'cockpit', 'inbox', 'context'].includes(id));
    for (const item of [...barItems(undefined, flatTabs(undefined, flat), true), 'search', 'settings', 'more']) expect(PIXEL_TABS[item], item).toBeDefined();
  });

  it('Zody: yedi hâlin büyük, küçük ve çerçevesiz haritası var', () => {
    for (const m of MOODS) {
      expect(faceRows(m, true).map(r => r.length), m).toEqual(Array(7).fill(17));
      expect(faceRows(m, false).map(r => r.length), m).toEqual(Array(6).fill(11));
      for (const size of ['big', 'small'] as const) {
        const p = zodyPaths(m, size);
        for (const part of [p.frame, p.screen, p.cheek, p.mouth || 'uyku', p.eyes]) expect(part, `${m} ${size}`).toBeTruthy();
      }
      expect(zodyPaths(m, 'bare')).toMatchObject({ frame: '', screen: '', cheek: '' });
      expect(zodyPaths(m, 'bare').eyes).toBeTruthy();
    }
    expect(MOODS.filter(m => markPath(m) !== null)).toEqual(['attention', 'done', 'music', 'sleep']);
  });

  it('kış beresi Zody ile aynı ende; yüzün üstünü örtmez, atkı yalnız büyükte', () => {
    for (const [big, w, chin] of [[true, 21, 14], [false, 13, 99]] as const) {
      const map = hatRows(big);
      for (const row of map) expect(row).toMatch(new RegExp(`^[.123]{${w}}$`));
      // Harita bir kare yukarıdan başlar; büyükte yüz 7.–13. satırlarda.
      const used = map.flatMap((row, y) => (/[123]/.test(row) ? [y - 1] : []));
      expect(used.filter(y => y > (big ? 6 : 3) && y < chin)).toEqual([]);
      expect(used.some(y => y >= chin)).toBe(big);
      expect(hatPaths(big).every(p => p.d.length > 0)).toBe(true);
    }
    expect(PIXEL_TONES.filter(t => t.effect === 'snow').map(t => t.id)).toEqual(['winter']);
  });

  it('kısa ifadeler ve yorgunluk en yakın hâle düşer', () => {
    expect([pixelMood('idle', 'ouch'), pixelMood('idle', 'wink'), pixelMood('idle', null, true), pixelMood('error', null)]).toEqual(['error', 'done', 'sleep', 'error']);
  });

  it('rakamlar: en sabit, rakam dışında yazıda bugünkü görünüm kalır', () => {
    expect(digits('15:28')!.w).toBe(17);
    expect(digits('11:11')!.w).toBe(17);
    expect(digits('✓')).toBeNull();
    expect(led(false, '15:28')).toEqual({});
    expect(led(true, '')).toEqual({});
    expect(led(true, '15:28').style).toMatch(/^--lw:17;--led:url\("data:image\/svg\+xml,[^"]+"\)$/);
  });
});

describe('Piksel yalnız adada', () => {
  it('Sekmeler düzeni aynen, camsız', () => {
    const { id, name, note, tone, glass, compact, ...rest } = themeOf('pixel');
    const tabs = themeOf('tabs');
    expect({ id, glass, tone }).toEqual({ id: 'pixel', glass: false, tone: PIXEL_TONES });
    expect(name && note).toBeTruthy();
    expect(compact).toBe(false);
    expect(rest).toEqual({ home: tabs.home, groups: 'flat', tour: tabs.tour, dots: tabs.dots, tokens: tabs.tokens, fresh: true });
    expect(tabs.tone).toBeNull();
  });

  it('stiller yalnız ada paketinde, her kural Piksel teması ve ada (ya da arama yan hapı) altında; süren hareket yok', () => {
    const css = read('src/styles/pixel.css').replace(/\/\*[\s\S]*?\*\//g, '');
    const selectors = [...css.replace(/@keyframes[^{]+\{(?:[^{}]*\{[^}]*\})+\s*\}/g, '').matchAll(/([^{}]+)\{/g)].flatMap(m => m[1]!.trim().split(/,\n/));
    for (const s of selectors) expect(s.trim()).toMatch(/^\[data-theme='pixel'\] (\.island\b|\.call-side\b|:is\(\.island\b[^)]*\.call-side\b)/);
    expect(css).not.toContain('infinite');
    // :is() içinde sözde öğe geçersizdir: kural sessizce hiç uygulanmaz.
    expect(css).not.toMatch(/:is\((?:[^()]|\([^()]*\))*::/);
    expect(read('src/styles/base.css')).not.toContain('pixel');
    for (const main of ['settings', 'start', 'dock', 'widgets', 'ask']) expect(read(`src/${main}/main.ts`)).not.toContain('pixel.css');
  });

  it('turuncu yok: çalışıyor, müzik ve AI aracı temanın renginde; diğer temalarda ve pencerelerde eski renk', () => {
    const css = read('src/styles/pixel.css');
    const base = /^\[data-theme='pixel'\] :is\(\.island, \.call-side\) \{([^}]+)\}/m.exec(css)![1]!;
    // --st-working kökte hesaplanır: yalnız --working değişirse hapın alt çizgisi turuncu kalır.
    for (const name of ['--working', '--st-working', '--coral', '--st-music', '--cover-fallback', '--tool-claude']) expect(base, name).toMatch(new RegExp(`${name}: [^;]*var\\(--accent`));
    for (const name of ['--amber', '--green', '--red', '--st-approval', '--st-done', '--st-error']) expect(css, name).not.toContain(`${name}:`);
    expect(agentColor('claude')).toBe('var(--tool-claude, #f0977a)');
    expect(TILE_COLORS.claude).toBe(agentColor('claude'));
  });

  it('zemin her açılışta aynı', () => {
    const run = () => {
      const out: number[] = [];
      groundCells(740, 460, (_x, _y, a) => out.push(a));
      return out;
    };
    const a = run();
    expect(a.length).toBe(123 * 77);
    expect(Math.min(...a)).toBeGreaterThan(0.04);
    expect(Math.max(...a)).toBeLessThan(0.36);
    expect(run()).toEqual(a);
  });

  it('kart zemini: ışık sağ altta, en uzun listeye de yeter, her seferinde aynı', () => {
    const run = () => {
      const out: [number, number, number][] = [];
      cardCells((x, y, a) => out.push([x, y, a]));
      return out;
    };
    const cells = run();
    expect(cells).toEqual(run());
    const mean = (keep: (x: number, y: number) => boolean) => {
      const part = cells.filter(c => keep(c[0], c[1])).map(c => c[2]);
      return part.reduce((a, b) => a + b, 0) / part.length;
    };
    expect(mean((x, y) => x > CARD.w - 100 && y > CARD.h - 60)).toBeGreaterThan(4 * mean((x, y) => x > 200 && x < 300 && y > CARD.h - 60));
    expect(Math.max(...cells.map(c => c[2]))).toBeLessThan(0.45);
    expect(CARD.h).toBeGreaterThanOrEqual(260);
    expect(CARD_LIGHTS[0].y).toBe(CARD.h + 10);
  });
});

it('üstü çizili simge: köşegen dolu, iki yanı boş', () => {
  for (const name of ['mic', 'head'] as const) {
    const at = new Set([...iconPath(name, true).d.matchAll(/M(\S+) (\S+?)h/g)].map(m => `${m[1]},${m[2]}`));
    for (let i = 0; i < 11; i++) {
      expect(at.has(`${i},${i}`)).toBe(true);
      expect(at.has(`${i - 1},${i}`) || at.has(`${i + 1},${i}`)).toBe(false);
    }
    expect(iconPath(name, true).d).not.toBe(iconPath(name).d);
  }
});
