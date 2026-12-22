import { describe, expect, it } from 'vitest';
import { awayCount, cardOf, cardsOf, companyNote, dailyDigest, dayCounts, daySummary, doneKey, firstWords, greeting, inboxOf, inboxTitle, inboxWhen, peekOf, recallWhen, recordApproval, recordDone, sessionDots, statusParts, type DoneEntry, type SessionCard } from '../src/lib/cockpit';
import type { AgentSession, ApprovalRequest } from '../src/lib/types';

const NOW = new Date(2026, 11, 4, 18, 47).getTime();
const MIN = 60_000;

const agent = (over: Partial<AgentSession>): AgentSession => ({
  id: 'a', tool: 'claude', project: 'zodyvels', status: 'running', step: 'Testleri çalıştırıyor', startedAt: 0, lastSeen: NOW, demo: false,
  steps: [], app: null, statusSince: NOW - 12 * MIN, turnStartedAt: NOW - 12 * MIN, turnEndedAt: null, turnFiles: 0,
  changed: [], todos: [], lastReply: null, mode: null, folder: null, subagents: 0, notes: [], canNote: false, canTask: false,
  ...over,
});

const approval = (over: Partial<ApprovalRequest>): ApprovalRequest =>
  ({ id: 'r1', sessionId: 'p', tool: 'codex', project: 'phone', kind: 'permission', action: 'Bash', detail: 'cargo test -p phone-proto', questions: [], createdAt: NOW, expiresAt: null, actionable: true, closedEarly: false, nativeOnly: false, files: [], ...over }) as ApprovalRequest;

describe('Kokpit selamı (K2)', () => {
  it('günün saatine göre selam ve ad', () => {
    expect(greeting(18, 'Deniz')).toBe('İyi akşamlar, Deniz');
    expect(greeting(9, '  ')).toBe('Günaydın');
    expect(companyNote(0)).toBe('');
    expect(companyNote(1)).toBe('bir ajan seninle');
    expect(companyNote(3)).toBe('3 ajan seninle');
  });

  it('bugün biten turlar bir kez sayılır, ertesi gün sayılmaz', () => {
    const done = agent({ id: 'b', status: 'done', statusSince: NOW - 3 * MIN, turnEndedAt: NOW - 3 * MIN });
    let log = recordDone([], [done, agent({})], NOW);
    expect(log).toHaveLength(1);
    expect(recordDone(log, [done], NOW)).toBe(log);
    log = recordDone(log, [{ ...done, turnEndedAt: NOW - MIN }], NOW);
    expect(log).toHaveLength(2);
    // Gelenler (K4) için kayıt kalır; günün sayısı yalnız bugünkü bitenleri sayar.
    expect(recordDone(log, [], NOW + 24 * 60 * MIN)).toBe(log);
    expect(dayCounts(log, [], 0, NOW + 24 * 60 * MIN).done).toBe(0);
    const counts = dayCounts(log, [agent({}), agent({ id: 'p', status: 'waiting_approval' })], 1, NOW);
    expect(counts).toEqual({ done: 2, waiting: 1, running: 1 });
  });

  it("Gelenler'de okunmamış: son bakıştan sonra gelen, Tamam denmemiş; onaylar sayılmaz", () => {
    const log = [
      { key: 'a:1', at: NOW - 10 * MIN, kind: 'done' as const },
      { key: 'b:2', at: NOW - MIN, kind: 'error' as const },
      { key: 'c:3', at: NOW - 2 * MIN, kind: 'done' as const },
      { key: 'approval:r1', at: NOW - MIN, kind: 'approval' as const },
    ];
    expect(awayCount(log, NOW - 5 * MIN)).toBe(2);
    expect(awayCount(log, NOW - 5 * MIN, new Set(['c:3']))).toBe(1);
    expect(awayCount(log, NOW)).toBe(0);
  });
});

describe('Kokpit kartları (K2)', () => {
  it('onayda tek düğme İzin ver, komut kartta', () => {
    const card = cardOf(agent({ id: 'p', tool: 'codex', project: 'phone', status: 'waiting_approval', statusSince: NOW - MIN }), approval({}), NOW);
    expect(card.name).toBe('phone · Codex');
    expect(card.status).toBe('Onay bekliyor · 1 dk');
    expect(card.code).toBe('cargo test -p phone-proto');
    expect(card.action).toBe('allow');
    expect(card.approvalId).toBe('r1');
    // Adadan karar verilemeyen istek: kart yalnız ayrıntıyı açar.
    expect(cardOf(agent({ status: 'waiting_approval' }), approval({ actionable: false }), NOW).action).toBe('open');
    // İstek adada yoksa komut yazılmaz.
    const bare = cardOf(agent({ status: 'waiting_approval', step: 'Onayını bekliyor' }), null, NOW);
    expect([bare.text, bare.code, bare.action]).toEqual(['Onayını bekliyor', null, 'open']);
  });

  it('çalışan ne yaptığını, biten son sözünü söyler', () => {
    const run = cardOf(agent({ changed: [{ path: 'a', name: 'a', added: 184, removed: 41, step: 1 }] }), null, NOW);
    expect(run.status).toBe('Çalışıyor · 12 dk');
    expect(run.text).toBe('Testleri çalıştırıyor');
    expect(run.files).toBe('1 dosya +184 −41');
    expect(run.action).toBe('open');
    const done = cardOf(agent({ status: 'done', statusSince: NOW - 3 * MIN, lastReply: '**Yazı şablonu** yenilendi, testler geçti.' }), null, NOW);
    expect(done.status).toBe('Bitti · 3 dk önce');
    expect(done.text).toBe('"Yazı şablonu yenilendi, testler geçti."');
    expect(done.action).toBe('ok');
  });

  it('en acil solda; Tamam denen biten kart düşer', () => {
    const done = agent({ id: 'd', status: 'done', turnEndedAt: NOW - MIN });
    const list = [agent({ id: 'r' }), done, agent({ id: 'p', status: 'waiting_approval' })];
    expect(cardsOf(list, [], new Set(), NOW).map(c => c.id)).toEqual(['p', 'r', 'd']);
    expect(cardsOf(list, [], new Set([doneKey(done)]), NOW).map(c => c.id)).toEqual(['p', 'r']);
  });

  it('son söz kısalır, kod blokları atılır', () => {
    expect(firstWords(null)).toBe('');
    expect(firstWords('Bitti:\n- README.md eklendi\n1. test geçti')).toBe('Bitti: README.md eklendi test geçti');
    expect(firstWords('Bak: ```\nkod\n``` [bağlantı](http://x) bitti')).toBe('Bak: bağlantı bitti');
    expect(firstWords('a'.repeat(200), 20)).toHaveLength(20);
  });
});

describe('Kapalı hapta oturum noktaları (K2)', () => {
  it('tek oturumda nokta yok; birden çokta en acil solda, en çok 5', () => {
    expect(sessionDots([agent({})])).toEqual([]);
    expect(sessionDots([agent({ status: 'done' }), agent({}), agent({ status: 'waiting_approval' })])).toEqual(['var(--st-approval)', 'var(--st-working)', 'var(--st-done)']);
    expect(sessionDots(Array.from({ length: 8 }, () => agent({})))).toHaveLength(5);
  });
});

describe('peekOf (göz atma, üç sütun)', () => {
  const card = (id: string) => ({ id }) as unknown as SessionCard;
  const ids = (cs: SessionCard[]) => cs.map(c => c.id);
  it('en çok üç şerit, sığmayanlar +N; odak en acil kart', () => {
    const p = peekOf(['a', 'b', 'c', 'd', 'e'].map(card), null);
    expect(ids(p.lanes)).toEqual(['a', 'b', 'c']);
    expect(p.more).toBe(2);
    expect(p.focus?.id).toBe('a');
  });
  it('şeritten seçilen oturum odağa geçer; şeritte değilse en acile döner', () => {
    const cards = ['a', 'b', 'c', 'd'].map(card);
    expect(peekOf(cards, 'c').focus?.id).toBe('c');
    expect(peekOf(cards, 'd').focus?.id).toBe('a');
    expect(peekOf(cards, 'gitti').focus?.id).toBe('a');
  });
  it('oturum yoksa boş', () => {
    expect(peekOf([], 'a')).toEqual({ lanes: [], more: 0, focus: null });
  });
  it('dünden kalanın zamanı', () => {
    const at = new Date(2026, 11, 3, 22, 10).getTime();
    expect(recallWhen(at, NOW)).toBe('dün 22:10');
    expect(recallWhen(new Date(2026, 11, 4, 9, 5).getTime(), NOW)).toBe('bugün 09:05');
    expect(recallWhen(new Date(2026, 11, 1, 9, 5).getTime(), NOW)).toBe('3 gün önce');
  });
  it('statusParts', () => {
    expect(statusParts('Çalışıyor · 12 dk')).toEqual(['Çalışıyor', '12 dk']);
    expect(statusParts('Hata')).toEqual(['Hata', '']);
  });
});

describe('Gelenler (K4)', () => {
  it('biten tur özetle, hata ayrı kayıt, süre ve dosyalar', () => {
    const done = agent({ id: 'b', project: 'blog', status: 'done', turnStartedAt: NOW - 21 * MIN, turnEndedAt: NOW - 3 * MIN, statusSince: NOW - 3 * MIN, lastReply: '**Yazı şablonu** yenilendi. Testler geçti.', changed: [{ path: 'a', added: 120, removed: 32 }] as AgentSession['changed'] });
    const err = agent({ id: 'x', project: 'api', status: 'error', step: 'cargo build bağlantı hatası', statusSince: NOW - 22 * MIN });
    const log = recordDone([], [done, err, agent({})], NOW);
    expect(log.map(e => e.kind)).toEqual(['done', 'error']);
    const [d, e] = log as DoneEntry[];
    expect(d).toMatchObject({ session: 'b', name: 'blog · Claude', files: '1 dosya +120 −32', took: 18 * MIN });
    expect(d!.text).toBe('Yazı şablonu yenilendi. Testler geçti.');
    expect(inboxTitle(d!)).toBe('blog · Claude bitirdi');
    expect(inboxWhen(d!, NOW)).toBe('3 dk önce · 18 dk sürdü');
    expect(inboxTitle(e!)).toBe('api · Claude durdu');
    expect(e!.text).toBe('cargo build bağlantı hatası');
    // Aynı hata iki kez yazılmaz.
    expect(recordDone(log, [err], NOW)).toBe(log);
  });

  it('verilen onay iz bırakır, bir kez; filtre ve sıra (en yeni üstte)', () => {
    const s = agent({ id: 'z', project: 'zodyvels' });
    let log = recordApproval([], { id: 'r9', kind: 'permission', action: 'Bash', detail: 'pnpm exe' }, s, 'allow', NOW);
    expect(log[0]).toMatchObject({ kind: 'approval', session: 'z', text: 'Bash: pnpm exe · sen izin verdin' });
    expect(inboxTitle(log[0]!)).toBe('zodyvels · onay');
    expect(recordApproval(log, { id: 'r9', kind: 'permission', action: 'Bash', detail: 'pnpm exe' }, s, 'allow', NOW)).toBe(log);
    log = recordApproval(log, { id: 'p1', kind: 'plan', action: '', detail: 'uzun plan' }, null, 'deny', NOW + MIN);
    expect(log[1]!.text).toBe('Plan · sen reddettin');
    log = recordDone(log, [agent({ id: 'b', status: 'done', turnEndedAt: NOW + 2 * MIN })], NOW + 2 * MIN);
    expect(inboxOf(log).map(e => e.kind)).toEqual(['done', 'approval', 'approval']);
    expect(inboxOf(log, 'approval')).toHaveLength(2);
    expect(inboxOf(log, 'error')).toHaveLength(0);
  });
});

describe('Günlük selam (K5)', () => {
  const entry = (key: string, at: number, kind: DoneEntry['kind']): DoneEntry => ({ key, at, kind, session: key, name: `${key} · Claude`, text: '', files: '', took: null });
  it('yalnız bugünkü kayıtlar, en yeni üstte, en çok üç satır; hata sayılır', () => {
    const log = [
      entry('dun', NOW - 24 * 60 * MIN, 'error'),
      entry('a', NOW - 50 * MIN, 'done'),
      entry('b', NOW - 40 * MIN, 'error'),
      entry('c', NOW - 30 * MIN, 'approval'),
      entry('d', NOW - 20 * MIN, 'done'),
      entry('e', NOW - 10 * MIN, 'done'),
    ];
    const d = dailyDigest(log, NOW);
    expect(d.errors).toBe(1);
    expect(d.recent.map(e => e.key)).toEqual(['e', 'd', 'c']);
    expect(d.more).toBe(2);
    expect(dailyDigest([], NOW)).toEqual({ errors: 0, recent: [], more: 0 });
  });
});

describe('daySummary (G6)', () => {
  it('sıfır olan parçaları atlar', () => {
    expect(daySummary({ done: 4, waiting: 1, running: 2 })).toBe('Bugün 4 bitti · 1 bekliyor · 2 çalışıyor');
    expect(daySummary({ done: 3, waiting: 0, running: 0 })).toBe('Bugün 3 bitti');
    expect(daySummary({ done: 0, waiting: 0, running: 1 })).toBe('Bugün 1 çalışıyor');
  });
  it('hepsi sıfırsa boş', () => {
    expect(daySummary({ done: 0, waiting: 0, running: 0 })).toBe('');
  });
});
