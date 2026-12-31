// Gösterge widget'ları (gauges.ts): hangi halkalar görünür, kartta ne yazar, hangi veri istenir.
import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { defaultSettings, type PlanAccount, type Settings } from '../src/lib/types';
import { choices, gauge, GAUGE_RINGS, gaugePrefs, groups, needs, ringOf, shownGauges, shut, toggled, type GaugeInput } from '../src/widgets/gauges';
import { FIRST_WIDGETS, GAUGE_WIDGETS, WIDGET_IDS, type WidgetLoad } from '../src/widgets/model';
import { railPrefs } from '../src/widgets/rail/kinds';

const NOW = 1_800_000_000_000;
const LOAD: WidgetLoad = { cpu: 34, cpuTemp: 62, cpuName: 'AMD Ryzen 5 6600H with Radeon Graphics', ramUsedGb: 7.1, ramTotalGb: 15.8, gpus: [{ name: 'NVIDIA GeForce RTX 3050 Ti Laptop GPU', util: 58, vramUsedGb: 1.8, vramTotalGb: 4, temp: 67, rail: true }] };
const account = (slot: 1 | 2, used: number): PlanAccount => ({ slot, label: '', dir: '', entry: 'cli', at: NOW - 60_000, fiveHour: { pct: used, resetsAt: NOW + 7_200_000 }, sevenDay: { pct: 10, resetsAt: NOW + 300_000_000 } });
function input(more: Partial<GaugeInput> = {}, change: (s: Settings) => void = () => {}): GaugeInput {
  const s = structuredClone(defaultSettings);
  s.features.planLimit = true;
  change(s);
  return { prefs: gaugePrefs(s), rail: railPrefs(s), load: LOAD, agents: [], accounts: [account(1, 38)], now: NOW, modules: { agents: true, system: true, noAi: false }, ...more };
}
const pick = (...on: string[]) => ({ rings: GAUGE_RINGS.map(id => ({ id, on: on.includes(id) })), face: 'icon' as const });
const off = { agents: false, system: true, noAi: true };

describe('göstergeler', () => {
  it('kimlikler ve varsayılanlar Rust ile aynı; ilk kurulumda gösterge yok', () => {
    const rust = readFileSync('src-tauri/src/settings.rs', 'utf8');
    const ids = /WIDGET_IDS: \[&str; \d+\] = \[([^\]]+)\]/.exec(rust)![1]!.match(/"([^"]+)"/g)!.map(s => s.slice(1, -1));
    expect([...WIDGET_IDS]).toEqual(ids);
    expect(Number(/FIRST_WIDGETS: usize = (\d+)/.exec(rust)![1])).toBe(FIRST_WIDGETS.length);
    expect(defaultSettings.features.widgetList).toEqual([...FIRST_WIDGETS]);
    expect(GAUGE_WIDGETS.slice(1).map(ringOf)).toEqual([...GAUGE_RINGS]);
    expect(shownGauges(input())).toEqual(['cpu', 'gpu', 'ram', 'claude1']);
  });

  it('kapalı modülün halkası görünmez, seçimi saklanır; hiç kalmazsa açık olanların ilki', () => {
    expect(shownGauges(input({ modules: off }))).toEqual(['cpu', 'gpu', 'ram']);
    expect(shownGauges(input({ prefs: pick('claude1'), modules: off }))).toEqual(['cpu']);
    expect(shownGauges(input({ modules: { agents: false, system: false, noAi: false } }))).toEqual([]);
    expect(toggled('ram', input({ modules: off }))!.filter(r => r.on).map(r => r.id)).toEqual(['cpu', 'gpu', 'claude1']);
  });

  it('nedeni söyler: AI kapalı, sistem kapalı', () => {
    expect(shut('codex', off)!.title).toBe('“AI kullanmıyorum” açık');
    expect(shut('claude1', { ...off, noAi: false })!.title).toBe('AI Yöneticisi modülü kapalı');
    expect(shut('ram', { agents: true, system: false, noAi: false })!.short).toBe('Sistem kapalı');
    expect(shut('cpu', off)).toBeNull();
    expect(choices(input({ modules: off })).filter(c => c.why).map(c => [c.id, c.on])).toEqual([['claude1', false], ['codex', false]]);
  });

  it('son halka kapatılamaz', () => {
    expect(toggled('cpu', input({ prefs: pick('cpu') }))).toBeNull();
    expect(toggled('gpu', input({ prefs: pick('cpu') }))!.filter(r => r.on).map(r => r.id)).toEqual(['cpu', 'gpu']);
    expect(toggled('gpu', input({ prefs: pick() }))!.filter(r => r.on).map(r => r.id), 'görünen ilk halka da seçili sayılır').toEqual(['cpu', 'gpu']);
  });

  it('ikinci hesap ancak bilinince; adı verilen hesabın altında Claude yazar', () => {
    expect(choices(input()).map(c => c.id)).not.toContain('claude2');
    expect(gauge('claude2', input())).toBeNull();
    const named = input({ accounts: [account(1, 38), account(2, 50)] }, s => (s.limits = { ...s.limits!, first: 'İş' }));
    expect(choices(named).filter(c => c.id.startsWith('claude')).map(c => [c.name, c.sub])).toEqual([['İş', 'Claude'], ['2. hesap', 'Claude']]);
    expect(toggled('gpu', input())!.map(r => r.id), 'gizli hesap listeden düşmez').toContain('claude2');
  });

  it('simge ortadayken derece yanda; derece ortadayken kısa ad', () => {
    expect(gauge('cpu', input())).toMatchObject({ value: '%34', side: '62°', temp: '62°', middle: null, foot: 'Ryzen 5 6600H' });
    expect(gauge('ram', input())).toMatchObject({ value: '%45', side: '7 GB', middle: null });
    const byTemp = input({ prefs: { ...pick('cpu'), face: 'temp' } });
    expect(gauge('cpu', byTemp)).toMatchObject({ side: 'CPU', middle: { text: '62°' } });
    expect(gauge('ram', byTemp)).toMatchObject({ side: 'RAM', middle: { text: '7', unit: 'GB' } });
    expect(gauge('claude1', byTemp)).toMatchObject({ value: '%62', side: '5 saat', middle: null, ai: { state: 'idle', tint: '#f0977a' } });
  });

  it('olmayan derece gösterilmez, nedeni ya da kısa ad yazılır', () => {
    const { cpuTemp: _, ...cold } = LOAD;
    for (const face of ['icon', 'temp'] as const) {
      const of = (load: WidgetLoad) => gauge('cpu', input({ prefs: { ...pick('cpu'), face }, load }))!;
      expect(of({ ...cold, cpuNoTemp: 'searching' })).toMatchObject({ side: 'aranıyor', temp: undefined, middle: null });
      expect(of({ ...cold, cpuNoTemp: 'missing' })).toMatchObject({ side: 'CPU', temp: undefined, middle: null });
    }
    expect(gauge('cpu', input({ load: null }))).toMatchObject({ fill: null, value: '' });
  });

  it('ısınan kart kırmızı', () => {
    const load = { ...LOAD, gpus: [{ ...LOAD.gpus![0]!, temp: 93, hot: true }] };
    expect(gauge('gpu', input({ load }))).toMatchObject({ hot: true, color: 'var(--red)', foot: 'Fazla ısındı' });
    expect(choices(input({ load })).find(c => c.id === 'gpu')!.color, 'seçenekteki nokta kendi renginde').toBe('#b39bff');
  });

  it('yalnız görünen halkaların verisi istenir', () => {
    const of = (ids: Parameters<typeof needs>[0], more: Partial<GaugeInput> = {}) => needs(ids, input(more));
    expect(of(['clock', 'system'])).toEqual({ ai: false, system: false, temps: false });
    expect(of(['gauge-ram'])).toEqual({ ai: false, system: true, temps: false });
    expect(of(['gauge-gpu'])).toEqual({ ai: false, system: true, temps: true });
    expect(of(['gauge-codex'])).toEqual({ ai: true, system: false, temps: false });
    expect(of(['gauges'], { prefs: pick('ram', 'claude1') })).toEqual({ ai: true, system: true, temps: false });
    expect(of(['gauges', 'gauge-claude1'], { modules: off })).toEqual({ ai: false, system: true, temps: true });
    expect(of(['gauge-cpu'], { modules: { agents: true, system: false, noAi: false } })).toEqual({ ai: false, system: false, temps: false });
  });

  it('ekleme listesi: göstergeler ayrı başlıkta, AI kapalıyken AI olanlar nedeniyle', () => {
    const list = groups(WIDGET_IDS, off, false);
    expect(list.plain).toEqual([...FIRST_WIDGETS]);
    expect(list.gauges.map(g => [g.id, !!g.why])).toEqual([['gauges', false], ['gauge-cpu', false], ['gauge-gpu', false], ['gauge-ram', false], ['gauge-claude1', true], ['gauge-codex', true]]);
    expect(groups(WIDGET_IDS, off, true).gauges).toHaveLength(7);
  });
});
