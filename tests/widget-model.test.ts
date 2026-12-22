import { describe, expect, it } from 'vitest';
import { aiWidget, clockLabel, clockWidget, musicWidget, noteWidget, timerWidget, todosWidget, untilNextMinute, AI_ROWS, TODO_ROWS } from '../src/widgets/model';
import type { AgentSession, CalEvent, MeterState, NowPlaying, PlanAccount, Todo } from '../src/lib/types';

const NOW = new Date(2026, 11, 18, 14, 5, 0).getTime();

function agent(id: string, status: AgentSession['status'], extra: Partial<AgentSession> = {}): AgentSession {
  return {
    id,
    tool: 'claude',
    project: `proje-${id}`,
    status,
    step: '',
    startedAt: NOW - 60_000,
    lastSeen: NOW - 1_000,
    demo: false,
    steps: [],
    app: null,
    statusSince: NOW - 30_000,
    turnStartedAt: null,
    ...extra,
  } as AgentSession;
}

describe('aiWidget', () => {
  it('bekleyen oturum çalışandan önce gelir ve satır sayısı sınırlıdır', () => {
    const agents = [agent('a', 'running', { step: 'Test yazıyor' }), agent('b', 'waiting_approval'), agent('c', 'done'), agent('d', 'running'), agent('e', 'error')];
    const view = aiWidget(agents, [], NOW);
    expect(view.rows).toHaveLength(AI_ROWS);
    expect(view.rows[0]!.id).toBe('b');
    expect(view.more).toBe(2);
    expect(view.lead.counts.work).toBe(2);
  });

  it('oturum yoksa sakin kart verir', () => {
    const view = aiWidget([], [], NOW);
    expect(view.rows).toEqual([]);
    expect(view.lead.title).toBe('Oturum yok');
  });

  it('uzun süredir sessiz "çalışıyor" bekliyora döner', () => {
    const stale = agent('a', 'running', { lastSeen: NOW - 20 * 60_000 });
    expect(aiWidget([stale], [], NOW).rows[0]!.tone).toBe('wait');
  });

  it('boş limit hesabı gösterilmez, veri olan kalan yüzdeyle gelir', () => {
    const empty: PlanAccount = { slot: 2, label: '', dir: '', entry: '', fiveHour: null, sevenDay: null, at: 0 };
    const live: PlanAccount = { slot: 1, label: 'İş', dir: '', entry: 'cli', fiveHour: { pct: 73, resetsAt: NOW + 3_600_000 }, sevenDay: null, at: NOW };
    const view = aiWidget([], [live, empty], NOW);
    expect(view.limits).toHaveLength(1);
    expect(view.limits[0]!.five!.left).toBe(27);
  });
});

describe('clockWidget', () => {
  it('saat ve tarih biçimlenir', () => {
    const view = clockWidget(NOW, null, null);
    expect(view.time).toBe('14:05');
    expect(view.date).toMatch(/Aralık/);
    expect(view.next).toBeNull();
  });

  it('plan yoksa ilk açık yapılacak sıradaki olur', () => {
    const todos: Todo[] = [{ id: 1, text: 'Rapor', done: true, tag: '' }, { id: 2, text: 'Testleri yaz', done: false, tag: 'Zodyvels' }];
    const view = clockWidget(NOW, [], todos);
    expect(view.next?.title).toBe('Testleri yaz');
    expect(view.next?.sub).toBe('#Zodyvels');
  });

  it('bugünün sıradaki planı yapılacaktan önce gelir', () => {
    const events: CalEvent[] = [{ id: 1, date: '2026-12-18', time: '15:00', title: 'Toplantı' }];
    const view = clockWidget(NOW, events, [{ id: 2, text: 'X', done: false, tag: '' }]);
    expect(view.next?.title).toBe('Toplantı');
    expect(view.next?.foot).toContain('15:00');
  });
});

describe('untilNextMinute', () => {
  it('bir sonraki dakika başına denk gelir', () => {
    expect(untilNextMinute(NOW)).toBe(60_050);
    expect(untilNextMinute(NOW + 59_000)).toBe(1_050);
  });
});

describe('todosWidget', () => {
  const todo = (id: number, done: boolean): Todo => ({ id, text: `iş ${id}`, done, tag: '' });

  it('açık işler önce gelir, satır sayısı sınırlıdır', () => {
    const list = [todo(1, true), todo(2, false), todo(3, false), todo(4, false), todo(5, false), todo(6, false), todo(7, false)];
    const view = todosWidget(list);
    expect(view.rows).toHaveLength(TODO_ROWS);
    expect(view.rows.every(t => !t.done)).toBe(true);
    expect(view.open).toBe(6);
    expect(view.more).toBe(1);
  });

  it('yer kalırsa biten işler sonda görünür', () => {
    const view = todosWidget([todo(1, true), todo(2, false)]);
    expect(view.rows.map(t => t.id)).toEqual([2, 1]);
    expect(view.more).toBe(0);
  });

  it('liste boşsa boş döner', () => {
    expect(todosWidget([])).toEqual({ rows: [], more: 0, open: 0, done: 0 });
  });
});

describe('musicWidget', () => {
  const now = (extra: Partial<NowPlaying> = {}): NowPlaying => ({
    title: 'Parça', artist: 'Sanatçı', app: 'Spotify', playing: true, positionMs: 0, durationMs: 1000, updatedAt: 0,
    artId: null, canToggle: true, canNext: true, canPrev: false, canSeek: false, demo: false, ...extra,
  });

  it('çalan yoksa null', () => {
    expect(musicWidget(null)).toBeNull();
  });

  it('başlık boşsa yedek ad kullanılır, düğme izinleri taşınır', () => {
    const view = musicWidget(now({ title: '' }))!;
    expect(view.title).toBe('Bilinmeyen parça');
    expect(view.canPrev).toBe(false);
    expect(view.canNext).toBe(true);
  });
});

describe('timerWidget', () => {
  const meter = (extra: Partial<MeterState> = {}): MeterState => ({
    id: 1, name: 'Pomodoro', color: '', sound: true, minutes: 25, endsAt: null, leftMs: 25 * 60_000, day: '', rounds: 0, doneMs: 0, ...extra,
  });

  it('süre ve oran çalışırken bitiş anından hesaplanır', () => {
    const view = timerWidget([meter({ endsAt: NOW + 10 * 60_000 })], NOW)!;
    expect(view.running).toBe(true);
    expect(view.label).toBe('10:00');
    expect(view.left).toBeCloseTo(0.4);
  });

  it('duraklatılmışken kalan süre gösterilir', () => {
    const view = timerWidget([meter({ leftMs: 90_000 })], NOW)!;
    expect(view.running).toBe(false);
    expect(view.label).toBe('01:30');
  });

  it('dolunca biter, tur sayısı yalnız bugünse gelir', () => {
    const view = timerWidget([meter({ leftMs: 0, rounds: 3, day: '2026-12-18' })], NOW)!;
    expect(view.finished).toBe(true);
    expect(view.rounds).toBe(3);
    expect(timerWidget([meter({ rounds: 3, day: '' })], NOW)!.rounds).toBe(0);
  });

  it('çalışan Zodymetre öne alınır; hiç yoksa null', () => {
    const view = timerWidget([meter({ id: 1 }), meter({ id: 2, endsAt: NOW + 60_000 })], NOW)!;
    expect(view.id).toBe(2);
    expect(timerWidget([], NOW)).toBeNull();
  });

  it('süre üste yuvarlanır ve saat biçimi çalışır', () => {
    expect(clockLabel(59_001)).toBe('01:00');
    expect(clockLabel(3_900_000)).toBe('1:05:00');
    expect(clockLabel(-5)).toBe('00:00');
  });
});

describe('noteWidget', () => {
  it('boş not null olur, satırlar kırpılıp en çok 8 tutulur', () => {
    expect(noteWidget('  \n ')).toBeNull();
    expect(noteWidget(undefined)).toBeNull();
    expect(noteWidget(' a \n\n b ')).toEqual(['a', 'b']);
    expect(noteWidget(Array.from({ length: 12 }, (_, i) => `s${i}`).join('\n'))).toHaveLength(8);
  });
});
