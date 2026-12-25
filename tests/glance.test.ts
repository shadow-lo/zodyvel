import { describe, expect, it } from 'vitest';
import { agentDot, GLANCE_MAX, menuOn, glanceHeight, glanceLines, HERO_COMPACT_SAVE, idleSay, musicStripOn, PLAN_SOON_MS, ROWS_HEAD_H, rowsMode, rowsSay, SESSION_MAX, SESSION_ROW_H, wheelLevel, type GlanceInput } from '../src/lib/glance';
import { DONE_FRESH_MS, type Scene } from '../src/lib/scene';
import type { CalEvent } from '../src/lib/types';

// Yerel saatle 10:00 (plan dakikaları yerel saate göre).
const NOW = new Date(2026, 11, 7, 10, 0).getTime();
const clock: Scene = { kind: 'clock', lead: null, failed: false };
const base: GlanceInput = { scene: clock, agents: [], todos: null, events: null, now: NOW };
type A = GlanceInput['agents'][number];
const agent = (id: string, status: A['status'], ago = 60_000, extra: Partial<A> = {}): A => ({
  id,
  project: `p-${id}`,
  status,
  statusSince: NOW - ago,
  turnStartedAt: null,
  step: '',
  lastReply: null,
  ...extra,
});
const plan = (id: number, time: string | null, date = '2026-12-07'): CalEvent => ({ id, date, time, title: `plan ${id}` });

describe('glanceLines', () => {
  it('onay ve uzaktan sahnesinde satır yok', () => {
    const agents = [agent('a', 'running')];
    expect(glanceLines({ ...base, agents, scene: { kind: 'approval', lead: null, failed: false } })).toEqual([]);
    expect(glanceLines({ ...base, agents, scene: { kind: 'remote', lead: null, failed: false } })).toEqual([]);
  });
  it('sahnedeki oturum tekrar edilmez; seni bekleyen çalışandan önce', () => {
    const agents = [agent('r', 'running', 60_000, { step: 'Testler' }), agent('w', 'waiting_input'), agent('lead', 'running')];
    const lines = glanceLines({ ...base, agents, scene: { kind: 'working', lead: 'lead', failed: false } });
    expect(lines.map(l => l.key)).toEqual(['w', 'r']);
    expect(lines[0]).toMatchObject({ tone: 'wait', text: 'cevabını bekliyor', go: { session: 'w' } });
    expect(lines[1]).toMatchObject({ tone: 'work', text: 'Testler', right: '1 dk' });
  });
  it('eski bitmiş oturum satıra girmez', () => {
    const agents = [agent('old', 'done', DONE_FRESH_MS + 1), agent('new', 'done', 60_000, { lastReply: '**Bitti**, testler yeşil.' })];
    const lines = glanceLines({ ...base, agents });
    expect(lines).toHaveLength(1);
    expect(lines[0]).toMatchObject({ key: 'new', tone: 'done', text: 'Bitti, testler yeşil.' });
  });
  it('hatayla duran oturum nedenini söyler', () => {
    const agents = [agent('l', 'error', 60_000, { step: 'Plan limitine takıldı' }), agent('x', 'error')];
    expect(glanceLines({ ...base, agents }).map(l => l.text)).toEqual(['Plan limitine takıldı', 'hata verdi']);
  });
  it('sıradaki yapılacak ve yakın plan; uzak plan ve gün boyu plan yok', () => {
    const todos = [
      { id: 1, text: 'eski', done: true, tag: '' },
      { id: 2, text: 'Z3', done: false, tag: '' },
      { id: 3, text: 'Z4', done: false, tag: '' },
    ];
    const lines = glanceLines({ ...base, todos, events: [plan(1, '11:30'), plan(2, null)] });
    expect(lines.map(l => [l.tone, l.text, l.right])).toEqual([
      ['plan', 'plan 1', '11:30'],
      ['todo', 'Z3', '2 iş'],
    ]);
    const far = new Date(NOW + PLAN_SOON_MS + 60_000);
    const time = `${String(far.getHours()).padStart(2, '0')}:${String(far.getMinutes()).padStart(2, '0')}`;
    expect(glanceLines({ ...base, events: [plan(3, time)] })).toEqual([]);
    expect(glanceLines({ ...base, events: [plan(4, '09:00')] })).toEqual([]);
  });
  it('kapalı modül (null) satır vermez', () => {
    expect(glanceLines({ ...base, todos: null, events: null })).toEqual([]);
  });
  it('kalabalıkta en çok GLANCE_MAX satır, sıradaki yapılacak son satırda kalır', () => {
    const agents = ['a', 'b', 'c', 'd'].map(id => agent(id, 'running'));
    const lines = glanceLines({ ...base, agents, todos: [{ id: 9, text: 'iş', done: false, tag: '' }] });
    expect(lines).toHaveLength(GLANCE_MAX);
    expect(lines.at(-1)!.tone).toBe('todo');
    expect(glanceLines({ ...base, agents })).toHaveLength(GLANCE_MAX);
  });
});

describe('idleSay', () => {
  it('uyku › yorgunluk › yapılacak sayısı › sakin', () => {
    expect(idleSay({ asleep: true, tired: true, openTodos: 3 })).toMatch(/^Sessizdeyim/);
    expect(idleSay({ asleep: false, tired: true, openTodos: 3 })).toMatch(/mola/);
    expect(idleSay({ asleep: false, tired: false, openTodos: 3 })).toBe('Her şey sakin. 3 yapılacağın var.');
    expect(idleSay({ asleep: false, tired: false, openTodos: 0 })).toMatch(/^Her şey sakin\./);
  });
});

describe('Z4 müzik şeridi', () => {
  const song = { title: 'Gece Yolu' };
  it('çalan ya da duraklatılmış parça varken, onay/uzaktan dışında görünür', () => {
    expect(musicStripOn(clock, song)).toBe(true);
    expect(musicStripOn({ kind: 'music', lead: null, failed: false }, song)).toBe(true);
    expect(musicStripOn({ kind: 'working', lead: 'a', failed: false }, song)).toBe(true);
    expect(musicStripOn({ kind: 'approval', lead: null, failed: false }, song)).toBe(false);
    expect(musicStripOn({ kind: 'remote', lead: null, failed: false }, song)).toBe(false);
  });
  it('modül kapalı (null) ya da başlıksız parça şerit açmaz', () => {
    expect(musicStripOn(clock, null)).toBe(false);
    expect(musicStripOn(clock, { title: '' })).toBe(false);
  });
  it('tekerlek sesi 2 adımla değiştirir, 0–100 dışına çıkmaz', () => {
    expect(wheelLevel(50, -100)).toBe(52);
    expect(wheelLevel(50, 3)).toBe(48);
    expect(wheelLevel(99, -1)).toBe(100);
    expect(wheelLevel(1, 1)).toBe(0);
    expect(wheelLevel(40, 0)).toBe(40);
  });
  it('müzik çalarken selam cümlesi parçanın adını tekrar etmez', () => {
    expect(idleSay({ asleep: false, tired: false, openTodos: 0, playing: true })).toBe('Müzik eşliğinde her şey sakin. Keyfini çıkar.');
    expect(idleSay({ asleep: false, tired: false, openTodos: 2, playing: true })).toBe('Müzik eşliğinde her şey sakin. 2 yapılacağın var.');
    expect(idleSay({ asleep: true, tired: false, openTodos: 0, playing: true })).toMatch(/^Sessizdeyim/);
  });
});

describe('R2 oturum satırları', () => {
  it('her oturum satırı kendi Dots durumunu taşır; plan/yapılacak taşımaz', () => {
    const agents = [
      agent('w', 'waiting_approval'),
      agent('t', 'running', 60_000, { steps: [] }),
      agent('b', 'running', 60_000, { steps: [{ state: 'now' } as never] }),
      agent('e', 'error'),
      agent('l', 'running', 60_000, { limit: { resetsAt: null, ready: false } }),
    ];
    const lines = glanceLines({ ...base, agents, all: true });
    expect(lines.map(l => [l.key, l.dot])).toEqual([
      ['w', 'onay'],
      ['t', 'dusunuyor'],
      ['b', 'calisiyor'],
      ['l', 'limit'],
    ]);
    const todos = [{ id: 1, text: 'Z3', done: false, tag: '' }];
    expect(glanceLines({ ...base, todos })[0]!.dot).toBeNull();
  });
  it('liste kipi: iki canlı oturumda açılır, sahnedeki de satıra girer, en çok SESSION_MAX', () => {
    const scene: Scene = { kind: 'working', lead: 'a', failed: false };
    expect(rowsMode(scene, [agent('a', 'running')], NOW)).toBe(false);
    const two = [agent('a', 'running'), agent('b', 'waiting_input')];
    expect(rowsMode(scene, two, NOW)).toBe(true);
    expect(rowsMode({ kind: 'approval', lead: null, failed: false }, two, NOW)).toBe(false);
    expect(glanceLines({ ...base, scene, agents: two, all: true }).map(l => l.key)).toEqual(['b', 'a']);
    const many = Array.from({ length: 6 }, (_, k) => agent(`r${k}`, 'running'));
    const todos = [{ id: 1, text: 'Z3', done: false, tag: '' }];
    const lines = glanceLines({ ...base, agents: many, todos, all: true });
    expect(lines).toHaveLength(SESSION_MAX + 1);
    expect(lines.at(-1)!.tone).toBe('todo');
  });
  it('hero cümlesi ve boy', () => {
    const lines = glanceLines({ ...base, agents: [agent('a', 'running'), agent('b', 'waiting_approval')], all: true });
    expect(rowsSay(lines).title).toBe('2 iş sürüyor, biri seni bekliyor');
    expect(glanceHeight(lines, true)).toBe(2 * SESSION_ROW_H + ROWS_HEAD_H - HERO_COMPACT_SAVE);
    expect(glanceHeight(lines, false)).toBe(2 * SESSION_ROW_H);
  });
});

describe('karşılama mini menüsü', () => {
  it('yalnız açıkken ve onay/uzaktan dışında', () => {
    expect(menuOn(false, clock)).toBe(false);
    expect(menuOn(true, clock)).toBe(true);
    expect(menuOn(true, { kind: 'approval', lead: null, failed: false })).toBe(false);
    expect(menuOn(true, { kind: 'remote', lead: null, failed: false })).toBe(false);
  });
  it('oturum Dots durumu satırla aynı; eski bitti/hata sessiz', () => {
    expect(agentDot(agent('a', 'waiting_approval'), NOW)).toBe('onay');
    expect(agentDot(agent('a', 'waiting_input'), NOW)).toBe('onay');
    expect(agentDot(agent('a', 'running'), NOW)).toBe('dusunuyor');
    expect(agentDot(agent('a', 'done'), NOW)).toBe('bitti');
    expect(agentDot(agent('a', 'error'), NOW)).toBe('hata');
    expect(agentDot(agent('a', 'done', DONE_FRESH_MS + 1), NOW)).toBe('bekliyor');
    expect(agentDot(agent('a', 'running', 0, { limit: { ready: false, resetsAt: null } as A['limit'] }), NOW)).toBe('limit');
  });
});
