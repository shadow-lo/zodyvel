import { describe, expect, it } from 'vitest';
import { DONE_FRESH_MS, dockItems, pickScene, sceneField, type SceneInput } from '../src/lib/scene';

const NOW = 1_000_000_000;
const base: SceneInput = { approvals: 0, remote: false, agents: [], selected: null, music: null, mail: 0, github: 0, now: NOW };
const agent = (id: string, status: SceneInput['agents'][number]['status'], ago = 0) => ({ id, status, statusSince: NOW - ago });
const song = { playing: true, title: 'Gece Yolu' };

describe('pickScene öncelik', () => {
  const full: SceneInput = { ...base, approvals: 1, remote: true, agents: [agent('a', 'running'), agent('b', 'done')], music: song };
  it('onay › uzaktan › çalışan › bitti › müzik › saat', () => {
    expect(pickScene(full).kind).toBe('approval');
    expect(pickScene({ ...full, approvals: 0 }).kind).toBe('remote');
    expect(pickScene({ ...full, approvals: 0, remote: false }).kind).toBe('working');
    expect(pickScene({ ...full, approvals: 0, remote: false, agents: [agent('b', 'done')] }).kind).toBe('done');
    expect(pickScene({ ...full, approvals: 0, remote: false, agents: [] }).kind).toBe('music');
    expect(pickScene(base).kind).toBe('clock');
  });
  it('bitti sahnesi bayatlayınca müziğe/saate döner', () => {
    const old = { ...base, agents: [agent('b', 'done', DONE_FRESH_MS + 1)] };
    expect(pickScene(old).kind).toBe('clock');
    expect(pickScene({ ...old, music: song }).kind).toBe('music');
  });
  it('duraklatılmış müzik sahne olmaz', () => {
    expect(pickScene({ ...base, music: { ...song, playing: false } }).kind).toBe('clock');
  });
  it('çalışan oturum: seçili önde, sonra çalışan, sonra girdi bekleyen', () => {
    const agents = [agent('w', 'waiting_input'), agent('r', 'running')];
    expect(pickScene({ ...base, agents }).lead).toBe('r');
    expect(pickScene({ ...base, agents, selected: 'w' }).lead).toBe('w');
  });
  it('bitti: en yeni, hata işaretli', () => {
    const s = pickScene({ ...base, agents: [agent('a', 'done', 5000), agent('b', 'error', 1000)] });
    expect(s).toEqual({ kind: 'done', lead: 'b', failed: true });
    expect(sceneField(s)).toBe('error');
  });
});

describe('dockItems', () => {
  it('G1: sahne dışındaki oturumun süresi dolan onayı noktayla işaretlenir', () => {
    const i = { ...base, agents: [agent('a', 'running'), { ...agent('b', 'waiting_approval'), missed: true }] };
    const d = dockItems(i, pickScene(i));
    expect(d[0]).toMatchObject({ id: 'ai', missed: true });
  });
  it('sahnedeki şey alt satırda tekrar etmez', () => {
    const i = { ...base, agents: [agent('a', 'running')], music: song, mail: 3 };
    const d = dockItems(i, pickScene(i));
    expect(d.map(x => x.id)).toEqual(['music', 'mail']);
  });
  it('müzik sahnesinde AI özeti ve sayılar', () => {
    const i = { ...base, agents: [agent('a', 'done', DONE_FRESH_MS * 2)], music: song, github: 2 };
    expect(dockItems(i, pickScene(i))).toEqual([
      { id: 'ai', label: 'AI', value: '1 oturum' },
      { id: 'github', label: 'GitHub', value: '2' },
    ]);
  });
  it('en çok 4 öğe, sıfır sayılar yok', () => {
    const i = { ...base, agents: [agent('a', 'running'), agent('b', 'running')], approvals: 1, music: song, mail: 1, github: 1 };
    const d = dockItems(i, pickScene(i));
    expect(d.length).toBeLessThanOrEqual(4);
    expect(dockItems(base, pickScene(base))).toEqual([]);
  });
  it('renk alanı her zaman sahneyle aynı (çalışan sahnede turuncu, saatte yok)', () => {
    const cases: SceneInput[] = [
      { ...base, approvals: 1 },
      { ...base, remote: true },
      { ...base, agents: [agent('a', 'running')] },
      { ...base, agents: [agent('a', 'done')] },
      { ...base, music: song },
      base,
    ];
    expect(cases.map(c => [pickScene(c).kind, sceneField(pickScene(c))])).toEqual([
      ['approval', 'approval'],
      ['remote', 'remote'],
      ['working', 'working'],
      ['done', 'done'],
      ['music', 'music'],
      ['clock', null],
    ]);
  });
  it('saat sahnesinde alan yok', () => {
    expect(sceneField(pickScene(base))).toBeNull();
  });
});
