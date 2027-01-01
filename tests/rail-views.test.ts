// Çentikteki rayın gösterdikleri: AI geçişi (ai.ts), bilgisayar görünümü (system.ts) ve ortak kuralları (kinds.ts).
import { describe, expect, it } from 'vitest';
import { defaultSettings, type AgentSession, type PlanAccount, type Settings } from '../src/lib/types';
import type { NoTemp, WidgetLoad } from '../src/widgets/model';
import { AI_RINGS, aiRows, aiTarget, type AiInput } from '../src/widgets/rail/ai';
import { changed, closed, opens, ordered, railNotes, railPrefs, shownRings, withHidden } from '../src/widgets/rail/kinds';
import { cpuLabel, gpuLabel, SYSTEM_RINGS, systemRows } from '../src/widgets/rail/system';

const NOW = 1_800_000_000_000;
const HOUR = 3_600_000;
const settings = (change: (s: Settings) => void = () => {}) => {
  const s = structuredClone(defaultSettings);
  change(s);
  return s;
};
const prefs = (change?: Parameters<typeof settings>[0]) => railPrefs(settings(change));

describe('ortak', () => {
  it('seçilen görünümün modülü kapalıysa widget paneli açılır', () => {
    const of = (kind: 'widgets' | 'ai' | 'system', agents: boolean, system: boolean) => opens(settings(s => ((s.features.drawerKind = kind), (s.modules.agents = agents), (s.modules.system = system))));
    expect([of('widgets', true, true), of('ai', true, false), of('system', false, true)]).toEqual(['widgets', 'ai', 'system']);
    expect([of('ai', false, true), of('system', true, false)]).toEqual(['widgets', 'widgets']);
  });

  it('modülü kapalı görünüm seçilemez; nedeni ve ayar satırı söylenir', () => {
    const of = (agents: boolean, system: boolean, noAi = false) => closed({ agents, system, noAi }).map(c => [c.id, c.why, c.row]);
    expect(of(true, true)).toEqual([]);
    expect(of(false, true)).toEqual([['ai', 'AI Yöneticisi modülü kapalı.', 'Oturumları adada göster']]);
    expect(of(false, false, true)).toEqual([['ai', 'Yapay zekâ kapalı.', 'Yapay zekâ kullan'], ['system', 'modülü kapalı.', 'İşlemci, ekran kartı ve bellek']]);
  });

  it('dişli panelindeki açıklamalar: kapalı görünüm ve AI rayında kapalı limit kartları', () => {
    const all = { agents: true, system: true };
    const pages = (...args: Parameters<typeof railNotes>) => railNotes(...args).map(n => [n.name, n.link, n.page]);
    expect([pages('ai', all, true), pages('system', all, false)]).toEqual([[], []]);
    expect(pages('ai', { agents: true, system: false }, false)).toEqual([[undefined, 'Limit ve kullanım', 'limit'], ['Bilgisayar', 'Bilgisayar', 'pc']]);
    expect(pages('system', { agents: false, system: true }, false)).toEqual([['AI', 'Yapay zekâ', 'ai']]);
  });

  it('halka listesi: bilinmeyen ve tekrar atılır, eksik sona açık eklenir', () => {
    expect(ordered([{ id: 'codex', on: false }, { id: 'x', on: true }, { id: 'codex', on: true }], AI_RINGS)).toEqual([{ id: 'codex', on: false }, { id: 'claude1', on: true }, { id: 'claude2', on: true }]);
    expect(ordered([], SYSTEM_RINGS).map(r => r.id)).toEqual(['cpu', 'gpu', 'ram']);
  });

  it('panelde olmayan halka sırası değişince kaybolmaz', () => {
    const all = [{ id: 'claude1', on: true }, { id: 'claude2', on: true }, { id: 'codex', on: true }];
    expect(withHidden([{ id: 'codex', on: false }, { id: 'claude1', on: true }], all)).toEqual([{ id: 'codex', on: false }, { id: 'claude1', on: true }, { id: 'claude2', on: true }]);
  });

  it('değişiklik yalnız kendi görünümüne yazılır', () => {
    const p = prefs();
    const next = changed(p, 'system', { face: 'temp' });
    expect([next.systemFace, next.aiFace, next.system]).toEqual(['temp', p.aiFace, p.system]);
    expect(changed(p, 'ai', { rings: [{ id: 'codex', on: true }] }).ai).toEqual([{ id: 'codex', on: true }]);
  });

  it('hepsi kapalı gelirse boş ray olmaz', () => {
    const rows = systemRows({ ...prefs(), system: SYSTEM_RINGS.map(id => ({ id, on: false })) }, null);
    expect(shownRings(rows).map(r => r.id)).toEqual(['cpu']);
  });
});

const agent = (id: string, more: Partial<AgentSession> = {}) => ({ id, tool: 'claude', status: 'waiting_input', app: 'Claude', steps: [], lastSeen: NOW - 1000, ...more }) as AgentSession;
const account = (slot: 1 | 2, five: number, week: number, more: Partial<PlanAccount> = {}): PlanAccount => ({
  slot, label: '', dir: '', entry: 'cli', at: NOW - 60_000,
  fiveHour: { pct: 100 - five, resetsAt: NOW + 2 * HOUR + 600_000 }, sevenDay: { pct: 100 - week, resetsAt: NOW + 70 * HOUR }, ...more,
});
const ai = (more: Partial<AiInput> = {}, change?: Parameters<typeof settings>[0]): AiInput => ({
  prefs: prefs(s => {
    s.features.planLimit = true;
    change?.(s);
  }),
  agents: [], accounts: [account(1, 62, 81)], now: NOW, ...more,
});

describe('AI geçişi', () => {
  it('halka 5 saatlik limitten kalanı gösterir, kart haftalığı ve yenilenmeyi de', () => {
    const [claude, codex] = aiRows(ai());
    expect(claude!.ring).toMatchObject({ id: 'claude1', color: '#f0977a', fill: 0.62, top: '%62', card: { title: 'Claude', wait: false, values: [{ text: '%62', unit: '5 saat', low: false }, { text: '%81', unit: 'Hafta', low: false }] } });
    expect(claude!.ring.card.foot).toBe('2 sa 10 dk sonra yenilenir');
    expect(codex!.ring).toMatchObject({ id: 'codex', fill: null, top: '–', card: { title: 'Codex', values: [{ text: '–', unit: 'Limit bilgisi yok' }], foot: 'Açık oturum yok' } });
  });

  it('ikinci hesap ancak bilinince görünür', () => {
    const names = (input: AiInput) => aiRows(input).map(r => r.name);
    expect(names(ai())).toEqual(['Claude', 'Codex']);
    expect(names(ai({ accounts: [account(1, 62, 81), account(2, 40, 50)] }))).toEqual(['Claude · 1. hesap', 'Claude · 2. hesap', 'Codex']);
    expect(names(ai({ agents: [agent('a', { account: 2 })] }))).toHaveLength(3);
    expect(names(ai({}, s => (s.limits = { ...s.limits!, first: 'İş', second: 'Kişisel' })))).toEqual(['Claude · İş', 'Claude · Kişisel', 'Codex']);
    expect(names(ai({}, s => (s.limits = { ...s.limits!, secondDir: 'C:/x' })))).toHaveLength(3);
  });

  it('oturum kendi hesabının halkasında; hesabı bilinmeyen birincinin', () => {
    const input = ai({ agents: [agent('a', { status: 'running' }), agent('b', { account: 2, status: 'waiting_approval' }), agent('c', { tool: 'codex' })] });
    expect(aiRows(input).map(r => r.state)).toEqual(['working', 'waiting', 'idle']);
    const second = aiRows(input)[1]!;
    expect(second.ring.card).toMatchObject({ title: 'Onay bekliyor', wait: true, foot: 'Claude · 2. hesap' });
  });

  it('limit azalınca halka kırmızı, Zody kendi renginde kalır', () => {
    const row = aiRows(ai({ accounts: [account(1, 9, 80)] }))[0]!;
    expect([row.ring.color, row.tint, row.ring.card.values[0]!.low, row.ring.card.values[1]!.low]).toEqual(['var(--red)', '#f0977a', true, false]);
    expect(aiRows(ai({ accounts: [account(1, 10, 80)] }))[0]!.ring.color).toBe('#f0977a');
  });

  it('limit yokken de düzgün: kapalı, okunamadı', () => {
    const unit = (input: AiInput) => aiRows(input)[0]!.ring.card.values;
    expect(unit(ai({ accounts: [] }))).toEqual([{ text: '–', unit: 'Limit okunamadı', low: false }]);
    expect(unit(ai({ accounts: [] }, s => (s.features.planLimit = false)))).toEqual([{ text: '–', unit: 'Limit kartları kapalı', low: false }]);
    expect(aiRows(ai({ accounts: [], agents: [agent('a')] }))[0]!.ring).toMatchObject({ fill: null, top: '–', card: { foot: '1 oturum açık' } });
  });

  it('eski veri yaşını söyler, yenilenen pencere dolu görünür', () => {
    const foot = (more: Partial<PlanAccount>) => aiRows(ai({ accounts: [account(1, 62, 81, more)] }))[0]!.ring;
    expect(foot({ at: NOW - 3 * HOUR }).card.foot).toBe('Son bilinen, 3 sa önce');
    expect(foot({ fiveHour: { pct: 90, resetsAt: NOW - 1 } })).toMatchObject({ fill: 1, top: '%100', card: { foot: 'Limit yenilendi' } });
  });

  it('tıklayınca o hesabın son oturumu; onay bekliyorsa ya da pencere bilinmiyorsa ada', () => {
    const agents = [agent('eski', { lastSeen: NOW - 9000 }), agent('yeni', { lastSeen: NOW - 100 }), agent('penceresiz', { lastSeen: NOW, app: null }), agent('öbür', { account: 2, lastSeen: NOW })];
    expect(aiTarget('claude1', ai({ agents }))).toBe('yeni');
    expect(aiTarget('claude2', ai({ agents }))).toBe('öbür');
    expect(aiTarget('codex', ai({ agents }))).toBeNull();
    expect(aiTarget('claude1', ai({ agents: [...agents, agent('onay', { status: 'waiting_approval' })] }))).toBeNull();
  });
});

const load = (more: Partial<WidgetLoad> = {}): WidgetLoad =>
  ({ cpu: 34.4, ramUsedGb: 7.2, ramTotalGb: 15.7, cpuTemp: 61.6, cpuName: 'AMD Ryzen 5 6600H with Radeon Graphics', gpus: [{ name: 'AMD Radeon(TM) Graphics', util: 3, vramUsedGb: 0, vramTotalGb: 0 }, { name: 'NVIDIA GeForce RTX 3050 Ti Laptop GPU', util: 58, vramUsedGb: 1.8, vramTotalGb: 4, temp: 67, rail: true }], ...more }) as WidgetLoad;
const system = (l: WidgetLoad | null, face: 'icon' | 'temp' = 'icon') => systemRows({ ...prefs(), systemFace: face }, l);

describe('bilgisayar görünümü', () => {
  it('simge: altında kullanım ve sıcaklık; kartlar', () => {
    const [cpu, gpu, ram] = system(load());
    expect(cpu!.ring).toMatchObject({ fill: 0.34, top: '%34', below: '62°', hot: false, card: { title: 'İşlemci', values: [{ text: '%34', unit: 'kullanım' }, { text: '62°' }], foot: 'Ryzen 5 6600H' } });
    expect(gpu!.ring).toMatchObject({ top: '%58', below: '67°', card: { foot: 'RTX 3050 Ti · 1,8 / 4 GB' } });
    expect(ram!.ring).toMatchObject({ top: '%46', below: '7 GB', card: { values: [{ text: '%46', unit: 'dolu' }], foot: '7 / 16 GB' } });
    expect([cpu, gpu, ram].map(r => r!.middle)).toEqual([null, null, null]);
  });

  it('derece: ortada derece ve bellek miktarı, altında kısa ad ve kullanım', () => {
    const rows = system(load(), 'temp');
    expect(rows.map(r => r.middle)).toEqual([{ text: '62°' }, { text: '67°' }, { text: '7', unit: 'GB' }]);
    expect(rows.map(r => [r.ring.top, r.ring.below])).toEqual([['CPU', '%34'], ['GPU', '%58'], ['RAM', '%46']]);
  });

  it('derece yoksa yerine nedeni yazılır, sayı uydurulmaz', () => {
    const bare = (cpuNoTemp: NoTemp, noTemp: NoTemp) => load({ cpuTemp: undefined, cpuNoTemp, gpus: [{ name: 'Intel(R) UHD Graphics', util: 12, vramUsedGb: 0, vramTotalGb: 0, noTemp, rail: true }] });
    const seen = (l: WidgetLoad) => system(l).slice(0, 2).map(r => [r.ring.below, r.ring.card.foot, r.note]);
    const now = bare('searching', 'asleep');
    expect(seen(now)).toEqual([['aranıyor', 'Sıcaklık sensörü aranıyor', 'Kullanım. Sıcaklık sensörü aranıyor'], ['uyuyor', 'Kart uyurken sıcaklık okunmaz', 'Kullanım. Kart uyurken sıcaklık okunmaz']]);
    expect(system(now)[0]!.ring.card.values).toEqual([{ text: '%34', unit: 'kullanım' }]);
    expect(system(now)[0]!.ring.label).toBe('İşlemci: yüzde 34, Sıcaklık sensörü aranıyor');
    // Hiç vermeyen bilgisayarda halkanın altı boş kalır; nedeni kartta.
    const never = bare('missing', 'missing');
    expect(seen(never)).toEqual([[undefined, 'Bilgisayar sıcaklık vermiyor', 'Kullanım. Bilgisayar sıcaklık vermiyor'], [undefined, 'Kart sıcaklık vermiyor', 'Kullanım. Kart sıcaklık vermiyor']]);
    const lost = bare('lost', 'missing');
    expect(seen(lost)[0]).toEqual([undefined, "HWiNFO'dan sıcaklık gelmiyor", "Kullanım. HWiNFO'dan sıcaklık gelmiyor"]);
    for (const l of [now, never, lost]) {
      expect(system(l, 'temp').slice(0, 2).map(r => [r.middle, r.ring.below])).toEqual([[null, '%34'], [null, '%12']]);
      expect(JSON.stringify([...system(l), ...system(l, 'temp')])).not.toMatch(/\b0°|--|NaN|undefined/);
    }
  });

  it('ilk ölçümden önce halka boş, ekran kartı yoksa çizgi', () => {
    expect(system(null).map(r => [r.ring.fill, r.ring.top, r.ring.below])).toEqual([[null, '', undefined], [null, '', undefined], [null, '', undefined]]);
    const none = system(load({ gpus: [] }))[1]!;
    expect([none.ring.fill, none.ring.top, none.note, none.ring.card.values[0]!.unit]).toEqual([null, '–', 'Bu bilgisayarda bulunamadı', 'Okunamadı']);
  });

  it('fazla ısınınca kırmızı', () => {
    const cpu = system(load({ cpuTemp: 97, cpuHot: true } as Partial<WidgetLoad>))[0]!;
    expect(cpu.ring).toMatchObject({ color: 'var(--red)', hot: true, card: { foot: 'Fazla ısındı' } });
    expect(cpu.ring.card.values[1]).toEqual({ text: '97°', low: true });
    expect(cpu.ring.label).toBe('İşlemci: yüzde 34, 97 derece, fazla ısındı');
  });

  it('adlar kısalır', () => {
    expect(['AMD Ryzen 5 6600H with Radeon Graphics', '12th Gen Intel(R) Core(TM) i7-12700H', 'Intel(R) Core(TM) i5-9400F CPU @ 2.90GHz', 'AMD Ryzen 9 5900X 12-Core Processor', 'AMD Ryzen AI 9 HX 370 w/ Radeon 890M', 'Intel(R) Core(TM) Ultra 7 155H'].map(cpuLabel)).toEqual([
      'Ryzen 5 6600H', 'Core i7-12700H', 'Core i5-9400F', 'Ryzen 9 5900X', 'Ryzen AI 9 HX 370', 'Core Ultra 7 155H',
    ]);
    expect(['NVIDIA GeForce RTX 3050 Ti Laptop GPU', 'AMD Radeon(TM) Graphics', 'Intel(R) Iris(R) Xe Graphics', 'NVIDIA GeForce GTX 1660 SUPER', 'AMD Radeon RX 7800 XT'].map(gpuLabel)).toEqual([
      'RTX 3050 Ti', 'Radeon Graphics', 'Iris Xe Graphics', 'GTX 1660 SUPER', 'Radeon RX 7800 XT',
    ]);
  });
});
