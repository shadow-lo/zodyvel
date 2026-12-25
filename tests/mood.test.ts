import { describe, expect, it } from 'vitest';
import { agentMood, HOLD_QUIET_MS, isTired, liveAgent, moodFor, NO_STREAK, pickLead, QUIET_MS, REST_MS, SLEEP_MS, TIRED_MS, trackWork, type MoodInput } from '../src/lib/mood';
import type { AgentSession } from '../src/lib/types';

const calm: MoodInput = { approvals: 0, errors: false, working: 0, musicPlaying: false, done: false, asleep: false };

describe('moodFor', () => {
  it('boştayken idle', () => {
    expect(moodFor(calm)).toBe('idle');
  });

  it('öncelik sırası: onay > hata > çalışıyor > müzik > bitti', () => {
    const all = { approvals: 1, errors: true, working: 2, musicPlaying: true, done: true, asleep: false };
    expect(moodFor(all)).toBe('attention');
    expect(moodFor({ ...all, approvals: 0 })).toBe('error');
    expect(moodFor({ ...all, approvals: 0, errors: false })).toBe('working');
    expect(moodFor({ ...all, approvals: 0, errors: false, working: 0 })).toBe('music');
    expect(moodFor({ ...calm, done: true })).toBe('done');
  });

  it('yalnız boşta ve bitti uykuya geçer', () => {
    expect(moodFor({ ...calm, asleep: true })).toBe('sleep');
    expect(moodFor({ ...calm, done: true, asleep: true })).toBe('sleep');
    expect(moodFor({ ...calm, musicPlaying: true, asleep: true })).toBe('music');
    expect(moodFor({ ...calm, working: 1, asleep: true })).toBe('working');
    expect(moodFor({ ...calm, approvals: 1, asleep: true })).toBe('attention');
  });
});

describe('pickLead', () => {
  const agents = [
    { id: 'a', status: 'done' as const },
    { id: 'b', status: 'running' as const },
    { id: 'c', status: 'waiting_approval' as const },
  ];

  it('seçilen hâlâ varsa onu, yoksa en önemli oturumu verir', () => {
    expect(pickLead(agents, 'a')?.id).toBe('a');
    expect(pickLead(agents, 'gitti')?.id).toBe('c');
    expect(pickLead(agents, null)?.id).toBe('c');
    expect(pickLead(agents.slice(0, 2), null)?.id).toBe('b');
    expect(pickLead([], null)).toBeNull();
  });
});

describe('liveAgent', () => {
  it('arka plan işini bekleyen oturum bir saat çalışıyor sayılır', () => {
    const holding = { ...base, holding: true };
    expect(liveAgent(holding, QUIET_MS + 1).status).toBe('running');
    expect(liveAgent(holding, HOLD_QUIET_MS + 1).status).toBe('waiting_input');
  });

  const base: AgentSession = {
    id: 'a', tool: 'claude', project: 'Demo', status: 'running', step: 'Düzenliyor', startedAt: 0, lastSeen: 0, demo: false,
    steps: [{ id: 1, kind: 'edit', target: 'a.ts', label: '', at: 0, state: 'done', sub: false }],
    app: null, statusSince: 0, turnStartedAt: null, turnEndedAt: null, turnFiles: 0,
    changed: [], todos: [], lastReply: null, mode: null, folder: null, subagents: 0, notes: [], canNote: false, canTask: false,
  };

  it('olay gelmeyen "çalışıyor" 5 dk sonra beklemeye döner, 10 dk sonra uyur', () => {
    expect(liveAgent(base, QUIET_MS - 1).status).toBe('running');
    const quiet = liveAgent(base, QUIET_MS + 1);
    expect(quiet.status).toBe('waiting_input');
    expect(quiet.asleep).toBe(false);
    expect(liveAgent(base, SLEEP_MS + 1).asleep).toBe(true);
  });

  it('süren bir adım varsa (uzun komut) çalışıyor kalır', () => {
    const busy = { ...base, steps: [{ ...base.steps[0]!, kind: 'bash' as const, state: 'now' as const }] };
    expect(liveAgent(busy, SLEEP_MS * 3).status).toBe('running');
  });

  it('bekleyen ya da bitmiş oturum 10 dk sessizse gezegeni uyur; onay bekleyen uyumaz', () => {
    expect(liveAgent({ ...base, status: 'done' }, SLEEP_MS + 1).asleep).toBe(true);
    expect(liveAgent({ ...base, status: 'waiting_input' }, SLEEP_MS - 1).asleep).toBeUndefined();
    expect(liveAgent({ ...base, status: 'waiting_approval' }, SLEEP_MS * 3).asleep).toBeUndefined();
    expect(agentMood('done', true)).toBe('sleep');
    expect(agentMood('done')).toBe('done');
  });
});

describe('yorgun Zody (G7)', () => {
  const H = 60 * 60_000;
  const run = (from: number, to: number, step = 60_000) => {
    let s = NO_STREAK;
    for (let t = from; t <= to; t += step) s = trackWork(s, true, t);
    return s;
  };

  it('3 saat aralıksız çalışınca yorulur, öncesinde yorulmaz', () => {
    expect(isTired(run(0, TIRED_MS - 60_000), true, TIRED_MS - 60_000)).toBe(false);
    expect(isTired(run(0, TIRED_MS), true, TIRED_MS)).toBe(true);
  });

  it('15 dakikadan kısa duraklama seriyi bozmaz', () => {
    // 2 saat çalış, 14 dk dur (tik yine gelir ama çalışan yok), sonra devam.
    let s = run(0, 2 * H);
    for (let t = 2 * H + 60_000; t < 2 * H + REST_MS; t += 60_000) s = trackWork(s, false, t);
    for (let t = 2 * H + REST_MS; t <= 3 * H + REST_MS; t += 60_000) s = trackWork(s, true, t);
    expect(s.from).toBe(0);
    expect(isTired(s, true, 3 * H + REST_MS)).toBe(true);
  });

  it('15 dakikadan uzun boşluk seriyi sıfırlar', () => {
    let s = run(0, 2 * H);
    s = trackWork(s, true, 2 * H + REST_MS + 60_000);
    expect(s.from).toBe(2 * H + REST_MS + 60_000);
  });

  it('15 dakika boşta kalınca normale döner', () => {
    const s = run(0, TIRED_MS);
    const idle = trackWork(s, false, TIRED_MS + 60_000);
    expect(isTired(idle, false, TIRED_MS + REST_MS - 60_000)).toBe(true);
    expect(isTired(idle, false, TIRED_MS + REST_MS)).toBe(false);
  });

  it('seri yoksa yorgun değil', () => {
    expect(isTired(NO_STREAK, false, 5 * H)).toBe(false);
  });
});
