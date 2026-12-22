import { describe, expect, it } from 'vitest';
import { defaultName, matchSave, matchSaved, parseWhen, quickReport, savedPlan, whenLabel, type RepoStat, type SavedJob } from '../src/lib/small-jobs';
import { jobsBrain, type World } from '../src/lib/chat';
import type { RepoView } from '../src/lib/localgit';

const saved = (over: Partial<SavedJob> = {}): SavedJob => ({ id: 1, name: 'Haftalık rapor', template: 'report', ask: 'projelerimin durum raporu', repo: '', model: 'sonnet', effort: 'low', when: { days: 16, hour: 17, minute: 0 }, created: 0, ...over });

describe('parseWhen', () => {
  it('günleri ve saati okur', () => {
    expect(parseWhen('bunu her pazartesi yap')).toEqual({ days: 1, hour: 9, minute: 0 });
    expect(parseWhen('her pazar')).toEqual({ days: 64, hour: 9, minute: 0 });
    expect(parseWhen('her cumartesi ve salı')).toEqual({ days: 32 | 2, hour: 9, minute: 0 });
    expect(parseWhen("her gün saat 8'de")).toEqual({ days: 0x7f, hour: 8, minute: 0 });
    expect(parseWhen('hafta içi 08:30')).toEqual({ days: 0x1f, hour: 8, minute: 30 });
    expect(parseWhen("her cuma akşam 6'da")).toEqual({ days: 16, hour: 18, minute: 0 });
    expect(parseWhen('her akşam')).toEqual({ days: 0x7f, hour: 18, minute: 0 });
    expect(parseWhen('haftalık')).toEqual({ days: 1, hour: 9, minute: 0 });
    expect(parseWhen('bunu kaydet')).toBeNull();
    expect(parseWhen('her gün saat 25')).toBeNull();
  });

  it('etiket', () => {
    expect(whenLabel({ days: 0x7f, hour: 8, minute: 5 })).toBe('Her gün 08:05');
    expect(whenLabel({ days: 0x1f, hour: 9, minute: 0 })).toBe('Hafta içi 09:00');
    expect(whenLabel({ days: 1 | 16, hour: 17, minute: 0 })).toBe('Her Pazartesi, Cuma 17:00');
  });
});

describe('matchSave / matchSaved', () => {
  it('yalnız "bunu …" + kaydet/zaman cümlelerini alır', () => {
    expect(matchSave('bunu her pazartesi yap')).toEqual({ when: { days: 1, hour: 9, minute: 0 }, name: null });
    expect(matchSave('Bu işi kaydet')).toEqual({ when: null, name: null });
    expect(matchSave('bunu "cuma raporu" adıyla kaydet')?.name).toBe('cuma raporu');
    expect(matchSave('bunu kaydet, adı sabah özeti olsun')?.name).toBe('sabah özeti');
    expect(matchSave('her pazartesi spor yap')).toBeNull();
    expect(matchSave('bunu yapılacaklara ekle')).toBeNull();
  });

  it('kayıtlı işi adıyla çağırır', () => {
    const list = [saved(), saved({ id: 2, name: 'rapor' })];
    expect(matchSaved('haftalık raporu çalıştır', list)?.id).toBe(1);
    expect(matchSaved('raporu başlat', list)?.id).toBe(2);
    expect(matchSaved('haftalık rapor nedir', list)).toBeNull();
    expect(savedPlan(saved())).toEqual({ template: 'report', ask: 'projelerimin durum raporu', repo: '', pick: { model: 'sonnet', effort: 'low' }, saved: 'Haftalık rapor' });
    expect(defaultName({ template: 'report', ask: 'x', repo: '' }, { days: 16, hour: 9, minute: 0 })).toBe('Haftalık proje durum raporu');
  });

  it('iş beyni kayıtlı işi karta çevirir', () => {
    const world = { now: new Date(), agents: [], approvals: [], music: null, today: null, battery: null, modules: { agents: true, music: true, today: true, system: true }, saved: [saved()] } as World;
    const r = jobsBrain.reply({ text: 'haftalık raporu çalıştır', via: 'text', world }) as { job?: { saved?: string }; text: string };
    expect(r.job?.saved).toBe('Haftalık rapor');
    expect(r.text).toContain('Her Cuma 17:00');
  });
});

describe('quickReport', () => {
  const repo = (name: string, over: Partial<RepoView> = {}): RepoView => ({ path: `C:/${name}`, name, branch: 'main', upstream: 'origin/main', ahead: 0, behind: 0, files: [], more: 0, slug: null, error: null, ...over });
  const now = new Date('2026-12-07T12:00:00Z');
  const gh = (name: string, over: Partial<RepoStat> = {}): RepoStat => ({ name, private: false, fork: false, archived: false, forks: 0, open: 0, pushed: '2026-12-06', ...over });

  it('yerel ve GitHub sayılarından kısa rapor + sıradaki adım', () => {
    const r = quickReport(
      [repo('Zodyvels', { more: 12, ahead: 3 }), repo('temiz'), repo('geri', { behind: 2 })],
      [gh('a/b', { open: 4, forks: 2 }), gh('a/c', { pushed: '2026-10-01' }), gh('a/old', { archived: true, open: 9 })],
      now,
    );
    expect(r.lines).toEqual([
      'Bu bilgisayarda 3 depo; 1 tanesinde commit bekleyen değişiklik var (en çok Zodyvels: 12).',
      '1 depo push bekliyor (Zodyvels 3 commit önde).',
      '1 depo geride; çekmek gerekebilir (geri).',
      "GitHub'da 2 depo; son 7 günde 1 tanesine push var.",
      'Açık issue/PR toplam 4 (en çok a/b: 4).',
      '1 deponun forku var; "forklarımı incele" dersen bakarım.',
    ]);
    expect(r.next).toBe('Zodyvels deposundaki 12 değişikliği gözden geçirip commitle');
  });

  it('kaynak yoksa söyler', () => {
    expect(quickReport(null, null, now)).toEqual({ lines: ["Ne Depolarım ne GitHub erişimim açık; Ayarlar'dan açarsan buraya sayılar gelir."], next: null });
    expect(quickReport([repo('a')], null, now)).toEqual({ lines: ['Bu bilgisayardaki 1 deponun hepsi temiz.'], next: null });
    expect(quickReport(null, [gh('a/b', { open: 2 })], now).next).toBe("a/b açık issue/PR'larına bak");
  });
});
