import { describe, expect, it } from 'vitest';
import { defaultSettings } from '../src/lib/types';
import { MINI, sizeFor, WINDOW } from '../src/island/levels';
import { aiCard, cleanPieces, HOME_MAX, HOME_PIECES, HOME_SIZE, homeDefaults, inLabel, limitCard, movePiece, nextCard, pieceOn, spendCard, togglePiece, waterFill, weekStrip } from '../src/lib/home';
import type { AgentSession, CalEvent, PlanAccount, Settings, Todo } from '../src/lib/types';
import type { UsageTotals } from '../src/lib/usage';

const NOW = new Date(2026, 11, 18, 19, 42).getTime();
const HOUR = 3_600_000;

const ev = (id: number, time: string | null, title: string, date = '2026-12-18'): CalEvent => ({ id, date, time, title });
const todo = (id: number, text: string, done = false, tag = ''): Todo => ({ id, text, done, tag });
const agent = (id: string, status: AgentSession['status'], statusSince = NOW - 60_000, step = ''): AgentSession =>
  ({ id, project: `p-${id}`, status, statusSince, step }) as unknown as AgentSession;
const account = (slot: 1 | 2, five: number, week: number, at = NOW): PlanAccount => ({
  slot,
  label: '',
  dir: '',
  entry: 'cli',
  fiveHour: { pct: five, resetsAt: NOW + 2 * HOUR },
  sevenDay: { pct: week, resetsAt: NOW + 50 * HOUR },
  at,
});
const usage = (cost: number, tokens: number): UsageTotals =>
  ({ input: 0, output: 0, cacheRead: 0, tokens, cost, unpriced: 0, messages: 0, sessions: 2, activeMs: 0, files: 0, added: 0, removed: 0, projects: [], models: [] });

describe('karşılama kartları', () => {
  it('kalan süreyi okunur yazar', () => {
    expect(inLabel(48 * 60_000)).toBe('48 dk sonra');
    expect(inLabel(90 * 60_000)).toBe('1 sa 30 dk sonra');
    expect(inLabel(5 * HOUR)).toBe('5 sa sonra');
    expect(inLabel(-1)).toBe('şimdi');
  });

  it('sıradaki: bugünün saatli planı yapılacaktan önce gelir', () => {
    const c = nextCard({ now: NOW, events: [ev(1, '20:30', 'Toplantı')], todos: [todo(1, 'Yaz')] });
    expect(c).toMatchObject({ kind: 'next', tone: 'plan', title: 'Toplantı', foot: '20:30 · 48 dk sonra', go: 'agenda' });
  });

  it('sıradaki: geçmiş ya da yarınki plan yoksa ilk açık yapılacak', () => {
    const c = nextCard({ now: NOW, events: [ev(1, '09:00', 'Sabah'), ev(2, '10:00', 'Yarın', '2026-12-19')], todos: [todo(1, 'Bitti', true), todo(2, 'Yaz', false, 'zody'), todo(3, 'Oku')] });
    expect(c).toMatchObject({ tone: 'todo', title: 'Yaz', sub: '#zody', foot: '2 açık iş', go: 'todos' });
    expect(nextCard({ now: NOW, events: [], todos: [todo(1, 'x', true)] })).toBeNull();
  });

  it('AI: bekleyen öne çıkar, sayılar doğru', () => {
    const c = aiCard([agent('a', 'running', NOW, 'Dosya düzenliyor'), agent('b', 'waiting_approval'), agent('c', 'done')], NOW);
    expect(c).toMatchObject({ kind: 'ai', tone: 'wait', title: 'p-b', sub: 'Onayını bekliyor', session: 'b', counts: { work: 1, wait: 1, done: 1, error: 0 } });
    expect(aiCard([agent('e', 'error', NOW - 60_000, 'Giriş gerekiyor')], NOW).sub).toBe('Giriş gerekiyor · 1 dk');
    expect(aiCard([], NOW)).toMatchObject({ tone: 'idle', session: null });
  });

  it('limit: en dar pencere büyük, her hesaba bir çubuk; veri yoksa kart yok', () => {
    const c = limitCard([account(1, 38, 10), account(2, 5, 76)], NOW);
    expect(c).toMatchObject({ kind: 'limit', left: 24, tone: 'warn' });
    expect(c && 'bars' in c ? c.bars.map(b => b.left) : []).toEqual([62, 24]);
    expect(limitCard([{ slot: 1, label: '', dir: '', entry: '', fiveHour: null, sevenDay: null, at: 0 }], NOW)).toBeNull();
  });

  it('harcama: kullanım yoksa kart yok', () => {
    expect(spendCard(usage(0, 0))).toBeNull();
    expect(spendCard(usage(1.84, 412_000))).toMatchObject({ kind: 'spend' });
  });

  it('parçalar: bilinmeyen ve yinelenen atılır, en çok 4', () => {
    expect(cleanPieces(['music', 'x', 'music', 'ai'])).toEqual(['music', 'ai']);
    expect(cleanPieces(HOME_PIECES.map(p => p.id))).toHaveLength(HOME_MAX);
    const d = homeDefaults();
    expect(cleanPieces(d.daily)).toEqual(d.daily);
    expect(cleanPieces(d.work)).toEqual(d.work);
    expect(defaultSettings.appearance.home).toEqual(d);
  });

  it('parça eklenir, çıkarılır, taşınır; yer yoksa değişmez', () => {
    expect(togglePiece(['music'], 'ai')).toEqual(['music', 'ai']);
    expect(togglePiece(['music', 'ai'], 'music')).toEqual(['ai']);
    expect(togglePiece(['music', 'day', 'weather', 'water'], 'ai')).toEqual(['music', 'day', 'weather', 'water']);
    expect(movePiece(['music', 'day', 'ai'], 'ai', -1)).toEqual(['music', 'ai', 'day']);
    expect(movePiece(['music', 'day'], 'music', -1)).toEqual(['music', 'day']);
    expect(movePiece(['music', 'day'], 'day', 1)).toEqual(['music', 'day']);
  });

  it('kapalı modülün parçası çizilmez', () => {
    const s = structuredClone(defaultSettings) as Settings;
    Object.assign(s.modules, { music: false, agenda: false, today: false, agents: false });
    Object.assign(s.features, { widgetWeather: false, water: false, planLimit: false, usage: false });
    expect(HOME_PIECES.filter(p => pieceOn(s, p.id))).toEqual([]);
    s.modules.today = true;
    s.features.usage = true;
    expect(HOME_PIECES.filter(p => pieceOn(s, p.id)).map(p => p.id)).toEqual(['day', 'limit']);
  });

  it('hafta şeridi pazartesiden başlar; yıl geçişi ve planlı gün', () => {
    const w = weekStrip(new Date(NOW), [ev(1, '10:00', 'Plan', '2026-12-19')]);
    expect(w.map(d => d.day)).toEqual([14, 15, 16, 17, 18, 19, 20]);
    expect(w.find(d => d.today)?.name).toBe('Cu');
    expect(w.filter(d => d.busy).map(d => d.day)).toEqual([19]);
    expect(w.filter(d => d.past)).toHaveLength(4);
    expect(weekStrip(new Date(2027, 0, 3), null).map(d => d.day)).toEqual([28, 29, 30, 31, 1, 2, 3]);
  });

  it('su doluluğu 0–1 arasında kalır', () => {
    expect(waterFill(2, 8)).toBe(0.25);
    expect(waterFill(12, 8)).toBe(1);
    expect(waterFill(1, 0)).toBe(0);
  });

  it('karşılama boyu pencereye sığar; diğer minileri etkilemez', () => {
    const s = sizeFor(1, 'ai', null, 'tabs', 0, HOME_SIZE);
    expect(s.w).toBe(HOME_SIZE.w);
    expect(s.h).toBeLessThanOrEqual(WINDOW.h);
    expect(sizeFor(1, 'ai', null, 'zody', 0, null)).toEqual(MINI);
  });
});
