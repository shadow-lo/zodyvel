import { describe, expect, it } from 'vitest';
import { ALL_REPOS, guessRepo, jobRequest, limitWarning, matchJob, needsRepo, repoIn, wantsAllRepos } from '../src/lib/job-match';
import { endedNote } from '../src/lib/jobs';
import { jobsBrain, rulesBrain, type World } from '../src/lib/chat';
import { dotTarget, type DotInput } from '../src/lib/dots';

describe('matchJob', () => {
  it('fork, issue, PR ve rapor cümlelerini tanır', () => {
    expect(matchJob('Projelerimdeki forkları incele')?.template).toBe('forks');
    expect(matchJob('shadow-lo/Zodyvels forklarına bir bak')).toEqual({ template: 'forks', ask: 'shadow-lo/Zodyvels forklarına bir bak', repo: 'shadow-lo/Zodyvels' });
    expect(matchJob("Yeni issue'ları özetle")?.template).toBe('issues');
    expect(matchJob("Açık PR'lara göz at")?.template).toBe('pulls');
    expect(matchJob('Pull request listele')?.template).toBe('pulls');
    expect(matchJob('Proje durum raporu hazırla')?.template).toBe('report');
  });

  it('serbest iş yalnız açık işaretle', () => {
    expect(matchJob('iş: bu haftanın planını çıkar')).toEqual({ template: 'free', ask: 'bu haftanın planını çıkar', repo: '' });
    expect(matchJob('Zody, görev: README için başlık öner')?.ask).toBe('README için başlık öner');
    expect(matchJob('Tauri 3 hakkında araştır')?.template).toBe('free');
    expect(matchJob('Bir mail yaz')).toBeNull();
    expect(matchJob('Merhaba')).toBeNull();
    expect(matchJob('fork')).toBeNull();
  });

  it('depo adını güvenle ayıklar', () => {
    expect(repoIn('acme/app.git forkları')).toBe('acme/app');
    expect(repoIn('acme/.. forkları')).toBe('');
    expect(repoIn('yarı/yarıya')).toBe('');
    expect(guessRepo('zodyvels forklarına bak', ['shadow-lo/other', 'shadow-lo/Zodyvels'])).toBe('shadow-lo/Zodyvels');
    expect(guessRepo('forklara bak', ['a/b'])).toBe('');
  });

  it('istek: ilk satır kullanıcının cümlesi, seviye hep Yaz, depo yoksa veri yok', () => {
    const plan = matchJob('acme/app forklarını incele')!;
    const req = jobRequest(plan, { model: 'opus', effort: 'high', repo: 'acme/app' });
    expect(req.prompt.split('\n')[0]).toBe('acme/app forklarını incele');
    expect(req).toMatchObject({ level: 'yaz', model: 'opus', effort: 'high', folder: null, github: { kind: 'forks', repo: 'acme/app' } });
    expect(jobRequest(plan, { model: 'sonnet', effort: 'low', repo: '' }).github).toBeNull();
    expect(needsRepo(plan)).toBe(true);
    expect(needsRepo(matchJob('proje durum raporu')!)).toBe(false);
    expect(jobRequest(matchJob('iş: plan çıkar')!, { model: 'sonnet', effort: 'low', repo: '' })).toMatchObject({ prompt: 'plan çıkar', github: null });
    // J7: hesap ve "limit açılınca" Rust'a gider; verilmezse otomatik/hemen.
    expect(jobRequest(matchJob('iş: plan çıkar')!, { model: 'sonnet', effort: 'low', repo: '' })).toMatchObject({ account: 0, afterReset: false });
    expect(jobRequest(matchJob('iş: plan çıkar')!, { model: 'sonnet', effort: 'low', repo: '', account: 2, afterReset: true })).toMatchObject({ account: 2, afterReset: true });
  });

  it('J4: projelerimdeki forklar = tüm depolar; sonuç notu riski saklamaz', () => {
    const plan = matchJob('Projelerimdeki forkları incele')!;
    expect(plan.template).toBe('forks');
    expect(wantsAllRepos(plan.ask)).toBe(true);
    expect(wantsAllRepos('acme/app forklarına bak')).toBe(false);
    expect(jobRequest(plan, { model: 'sonnet', effort: 'medium', repo: ALL_REPOS }).github).toEqual({ kind: 'allforks' });
    const warn = endedNote({ id: 1, title: 'Forklar', ok: true, warn: true, note: "9 forkun 2'si işe yarar görünüyor." });
    expect(warn.mood).toBe('attention');
    expect(warn.title).toContain('şüpheli');
    expect(endedNote({ id: 2, title: 'Forklar', ok: true, warn: false, note: '3 forkta yeni bir değişiklik yok.' }).title).toBe('Bitti! 3 forkta yeni bir değişiklik yok.');
  });

  it('limit uyarısı yalnız %10 ve altında', () => {
    expect(limitWarning([])).toBeNull();
    expect(limitWarning([null, 50])).toBeNull();
    expect(limitWarning([8, 70])).toContain('%8');
    expect(limitWarning([0])).toContain('dolmuş');
  });
});

describe('sohbet zinciri', () => {
  const w = { now: new Date(), agents: [], approvals: [], music: null, today: null, battery: null, modules: { agents: true, music: true, today: true, system: true } } as World;
  it('iş beyni kart önerir, kurallar iş cümlesini almaz', async () => {
    expect(await rulesBrain.reply({ text: 'forkları incele', via: 'text', world: w })).toBeNull();
    const r = await jobsBrain.reply({ text: 'forkları incele', via: 'text', world: w });
    expect(r?.job?.template).toBe('forks');
    expect(r?.steps).toBeUndefined();
  });
});

describe('Dots ve işler', () => {
  const calm: DotInput = { approvals: 0, errors: false, working: 0, busy: 0, done: false, notice: null, asleep: false, limits: [] };
  it('çalışan iş çalışıyor, sonucu bekleyen bildirim, onay hep önde', () => {
    expect(dotTarget({ ...calm, jobs: { running: 1, ready: 0 } })).toBe('calisiyor');
    expect(dotTarget({ ...calm, jobs: { running: 0, ready: 1 } })).toBe('bildirim');
    expect(dotTarget({ ...calm, approvals: 1, jobs: { running: 1, ready: 1 } })).toBe('onay');
  });
});
