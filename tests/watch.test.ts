import { describe, expect, it } from 'vitest';
import { watchText, type WatchFound } from '../src/lib/jobs';

const base: WatchFound = { first: false, known: 0, newCount: 0, pushedCount: 0, new: [], pushed: [] };

describe('nöbet cümlesi (N1)', () => {
  it('ilk bakış yalnız tanır, çentiğe çıkmaz', () => {
    expect(watchText({ ...base, first: true, known: 12 })).toEqual({ text: '12 forkunu tanıdım. Bundan sonra yeni gelenleri söyleyeceğim.', notice: null, ask: false, lines: [] });
    expect(watchText({ ...base, first: true }).notice).toBeNull();
  });

  it('yeni fork ve yeni push sorulur, uzun liste kısalır', () => {
    const r = watchText({ ...base, newCount: 5, new: ['a/x', 'b/x', 'c/x', 'd/x', 'e/x'], pushedCount: 1, pushed: ['f/x'] });
    expect(r.text).toBe('5 yeni fork var (a/x, b/x, c/x ve 2 tane daha), 1 fork yeni değişiklik almış (f/x). İnceleyeyim mi?');
    expect(r.notice).toBe('5 yeni fork var, inceleyeyim mi?');
    expect(watchText({ ...base, pushedCount: 2, pushed: ['a/x', 'b/x'] }).notice).toBe('2 fork değişmiş, inceleyeyim mi?');
  });

  it('bir şey yoksa sessiz', () => {
    expect(watchText(base)).toEqual({ text: '', notice: null, ask: false, lines: [] });
  });

  it('soru kartı yalnız sorulacaksa; kendiliğinden incelemede sorulmaz (N2)', () => {
    expect(watchText({ ...base, newCount: 1, new: ['a/x'] }).ask).toBe(true);
    const auto = watchText({ ...base, newCount: 1, new: ['a/x'], job: 7 });
    expect(auto).toEqual({ text: '1 yeni fork var (a/x). İncelemeye başladım, bitince haber veririm.', notice: '1 yeni fork var, inceliyorum', ask: false, lines: [] });
    expect(watchText({ ...base, first: true, known: 3 }).ask).toBe(false);
  });
  it('kırık CI ve bekleyen istekler satır olur, çentikte önce CI (N3)', () => {
    const extra = { ciRed: ['me/zodyvel'], newIssues: 1, newPulls: 2, issueRepos: ['me/zodyvel'], reviews: 1, reviewNames: ['ali/app#4'] };
    const r = watchText({ ...base, extra });
    expect(r.text).toBe('Depolarına baktım, şunlar dikkatini istiyor:');
    expect(r.lines).toEqual(['zodyvel ana dalında testler kırık', '1 yeni issue, 2 yeni PR geldi (zodyvel)', '1 PR incelemeni bekliyor (ali/app#4)']);
    expect(r.notice).toBe('zodyvel ana dalında test kırık');
    const rv = watchText({ ...base, extra: { ...extra, ciRed: [] } });
    expect(rv.notice).toBe('1 PR incelemeni bekliyor');
    const fk = watchText({ ...base, newCount: 1, new: ['a/x'], extra: { ...extra, ciRed: [], reviews: 0, reviewNames: [] } });
    expect([fk.ask, fk.notice, fk.lines.length]).toEqual([true, '1 yeni fork var, inceleyeyim mi?', 1]);
    expect(watchText({ ...base, first: true, known: 2, extra }).lines.length).toBe(3);
  });

  it('push edilmemiş yerel iş hatırlatılır (N4)', () => {
    const extra = { ciRed: [], newIssues: 0, newPulls: 0, issueRepos: [], reviews: 0, reviewNames: [], local: [{ name: 'Zodyvels', ahead: 4, staleDays: 0 }, { name: 'notlar', ahead: 0, staleDays: 5 }] };
    const r = watchText({ ...base, extra });
    expect(r.lines).toEqual(['Zodyvels: 4 commit push edilmemiş', 'notlar: 5 gündür kaydedilmemiş değişiklik var']);
    expect(r.notice).toBe('2 depoda kaydedilmemiş iş var');
    expect(watchText({ ...base, extra: { ...extra, local: [extra.local[0]!] } }).notice).toBe('Zodyvels deposunda kaydedilmemiş iş var');
  });
});
