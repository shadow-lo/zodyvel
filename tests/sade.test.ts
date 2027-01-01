import { describe, expect, it } from 'vitest';
import { brightShot, compactBar, compactSay, compactTab, compactTabs, firstIsHome, fitsSmall, glowOf, homeTiles, moreValue, paperOf, quickSays, SMALL_LINE, type GlowInput, type HomeInput } from '../src/lib/sade';
import type { Grammar } from '../src/lib/komut/tur';
import { rowText } from '../src/lib/github';
import { initials } from '../src/lib/format';
import { nextItem } from '../src/lib/tabbar';
import type { AgentStatus, ApprovalRequest, MeterState, ModeRun } from '../src/lib/types';
import type { Tab } from '../src/lib/tabs';

const ALL: Partial<Record<Tab, boolean>> = { ai: true, music: true, mail: true, today: true, zody: true, meters: true, modes: true, shelf: true, github: true, pc: true, apps: true };
const ask = (over: Partial<ApprovalRequest> = {}) =>
  ({ id: 'r1', kind: 'permission', action: 'Komut çalıştırmak istiyor', detail: 'pnpm test', files: [], risks: [], questions: [], actionable: true, ...over }) as unknown as ApprovalRequest;

describe('Sade çubuğu', () => {
  it('beş sekme çubukta, kalanı ızgarada; ajanda ve yapılacaklar yok', () => {
    const tabs = compactTabs({ ...ALL, agenda: true, todos: true });
    expect(compactBar(tabs)).toEqual({ bar: ['ai', 'music', 'mail', 'today', 'zody'], grid: ['meters', 'modes', 'shelf', 'github', 'pc', 'apps'] });
    expect(tabs).not.toContain('agenda');
    expect(tabs).not.toContain('todos');
  });
  it('kapalı modülün yerine sıradaki gelir', () => {
    expect(compactBar(compactTabs({ ...ALL, mail: false })).bar).toEqual(['ai', 'music', 'today', 'zody', 'meters']);
    expect(compactBar(compactTabs({ apps: true }))).toEqual({ bar: ['ai', 'apps'], grid: [] });
    expect(compactBar(compactTabs({}))).toEqual({ bar: ['ai'], grid: [] });
  });
  it('sırayla geçiş "…" ızgarasından da geçer', () => {
    const bar = [...compactBar(compactTabs(ALL)).bar, 'more' as Tab];
    expect(nextItem(bar, 'zody', 1)).toBe('more');
    expect(nextItem(bar, 'more', 1)).toBe('ai');
  });
  it('diğer temaların bölümleri karşılığına gider', () => {
    expect((['agenda', 'todos', 'inbox', 'music'] as Tab[]).map(compactTab)).toEqual(['today', 'today', 'ai', 'music']);
  });
  it('kapalı ada: izin çalışandan önce, boşta yazı yok', () => {
    expect(compactSay({ project: 'Web' }, 2)).toBe('Web izin istiyor');
    expect(compactSay(null, 2)).toBe('2 oturum çalışıyor');
    expect(compactSay(null, 0)).toBe('');
  });
});

describe('Ana sayfa', () => {
  const none = { agents: 0, approvals: 0, folded: 0, remote: false };
  it('ilk sekme: oturum ve onay yokken Ana sayfa, başlayınca AI', () => {
    expect(firstIsHome(none)).toBe(true);
    expect(firstIsHome({ ...none, agents: 1 })).toBe(false);
    expect(firstIsHome({ ...none, approvals: 1 })).toBe(false);
    expect(firstIsHome({ ...none, folded: 1 })).toBe(false);
    expect(firstIsHome({ ...none, remote: true })).toBe(false);
  });
  it('AI modülü kapalıyken de ilk sekme durur, sekme sayısı değişmez', () => {
    expect(compactBar(compactTabs({ ...ALL, ai: false }))).toEqual(compactBar(compactTabs(ALL)));
  });

  const now = new Date(2026, 11, 28, 12, 0);
  const empty: HomeInput = { now, events: null, todos: null, music: null, mail: 0, mode: null, battery: null };
  const event = (date: string, time: string | null) => ({ id: 1, date, time, title: 'Toplantı' });
  const todo = (id: number, done = false) => ({ id, text: 'x', done, tag: '' });
  const full: HomeInput = { now, events: [event('2026-12-28', '14:00')], todos: [todo(1), todo(2), todo(3, true)], music: { title: 'Şarkı', playing: true }, mail: 4, mode: 'Odak', battery: { percent: 80, charging: false } };
  const ids = (i: HomeInput) => homeTiles(i).map(t => t.id);
  it('kutular: plan, iş, şarkı', () => {
    expect(homeTiles(full).map(t => [t.label, t.value, t.go])).toEqual([['14:00', 'Toplantı', 'today'], ['Yapılacak', '2 iş kaldı', 'today'], ['Çalıyor', 'Şarkı', 'music']]);
  });
  it('verisi olmayanın yerine sıradaki gelir; hiç veri yoksa kutu yok', () => {
    expect(ids({ ...full, events: null, music: null })).toEqual(['todo', 'mail', 'mode']);
    expect(ids({ ...full, events: [], todos: [todo(1, true)], music: { title: 'Şarkı', playing: false }, mode: null })).toEqual(['mail', 'battery']);
    expect(ids({ ...empty, battery: full.battery })).toEqual(['battery']);
    expect(ids(empty)).toEqual([]);
  });
  it('bugün olmayan planda gün de yazar, gün boyu planda saat yok', () => {
    expect(homeTiles({ ...empty, events: [event('2026-12-30', '09:30')] })[0]!.label).toMatch(/^30 \S+ 09:30$/);
    expect(homeTiles({ ...empty, events: [event('2026-12-30', null)] })[0]!.label).toMatch(/^30 \S+ Gün boyu$/);
  });
});

describe('Mail ve GitHub satırı', () => {
  it('baş harfler', () => {
    expect(['Ayşe Yılmaz', 'github', '  ', 'ışık bir iki'].map(initials)).toEqual(['AY', 'G', '?', 'IB']);
  });
  it('GitHub alt yazısı durumu ve konuyu söyler', () => {
    expect(rowText({ tag: 'ci_failed', summary: 'test · Giriş' })).toBe('Derleme kırıldı: test · Giriş');
    expect(rowText({ tag: 'review', summary: 'Giriş' })).toBe('İnceleme bekliyor: Giriş');
    expect(rowText({ tag: 'review', summary: '' })).toBe('İnceleme bekliyor');
    expect(rowText({ tag: 'notif', summary: 'Yeni sürüm' })).toBe('Yeni sürüm');
    expect(rowText({ tag: null, summary: 'CI düzeldi ✓ · main' })).toBe('Derleme düzeldi');
  });
});

describe('küçük ekranda izin', () => {
  it('kısa komut sığar', () => {
    expect(fitsSmall(ask())).toBe(true);
    expect(fitsSmall(ask({ detail: 'a'.repeat(SMALL_LINE * 2) }))).toBe(true);
  });
  it('uzun, kısaltılmış, riskli ya da gizli karakterli komut sığmaz', () => {
    expect(fitsSmall(ask({ detail: 'a'.repeat(SMALL_LINE * 2 + 1) }))).toBe(false);
    expect(fitsSmall(ask({ detail: 'a\nb\nc' }))).toBe(false);
    expect(fitsSmall(ask({ full: 'pnpm test && rm x' }))).toBe(false);
    expect(fitsSmall(ask({ clipped: true }))).toBe(false);
    expect(fitsSmall(ask({ detail: 'pnpm te…' }))).toBe(false);
    expect(fitsSmall(ask({ detail: 'ls\u202e' }))).toBe(false);
    expect(fitsSmall(ask({ risks: [{ kind: 'delete', target: 'x' }] as ApprovalRequest['risks'] }))).toBe(false);
  });
  it('dosya değişikliği, plan ve soru büyük ekranda', () => {
    expect(fitsSmall(ask({ files: [{ path: 'a', name: 'a', added: 1, removed: 0 }] as ApprovalRequest['files'] }))).toBe(false);
    expect(fitsSmall(ask({ kind: 'plan' }))).toBe(false);
    expect(fitsSmall(ask({ kind: 'question' }))).toBe(false);
  });
});

describe('renk ışığı', () => {
  const none: GlowInput = { agents: [], approvals: 0, meters: [], mode: null };
  const agents = (...s: AgentStatus[]) => ({ ...none, agents: s.map(status => ({ status })) });
  it('Ana sayfa, Mail ve GitHub ışık almaz', () => {
    for (const v of ['home', 'mail', 'github'] as const) expect(glowOf(v, none), v).toBeNull();
  });
  it('AI: izin sarı, hepsi bittiyse yeşil, yoksa turuncu', () => {
    expect(glowOf('ai', agents('running', 'done'))?.am).toBe('var(--st-working)');
    expect(glowOf('ai', agents('done', 'done'))?.am).toBe('var(--st-done)');
    expect(glowOf('ai', agents('done', 'waiting_approval'))?.am).toBe('var(--st-approval)');
    expect(glowOf('ai', { ...agents('running'), approvals: 1 })?.am).toBe('var(--st-approval)');
  });
  it('camın arkası açık renkliyse ışık kısılır', () => {
    expect(brightShot([245, 245, 250, 255])).toBe(true);
    expect(brightShot([30, 60, 140, 255, 90, 90, 90, 255])).toBe(false);
  });
  it('müzik kapaktan; kapak yoksa vurgu rengine düşer', () => {
    expect(glowOf('music', none)).toEqual({ am: 'var(--cover, var(--accent))', am2: 'var(--cover-2, var(--accent))' });
  });
  it('Zodymetre ilk iki sayacın, Modlar açık modun rengi', () => {
    expect(glowOf('meters', { ...none, meters: [{ color: '#111111' }, { color: '#222222' }, { color: '#333333' }] })).toEqual({ am: '#111111', am2: '#222222' });
    expect(glowOf('meters', { ...none, meters: [{ color: '#111111' }] })).toEqual({ am: '#111111', am2: '#111111' });
    expect(glowOf('meters', none)).toEqual({ am: 'var(--accent)', am2: 'var(--accent)' });
    expect(glowOf('modes', none)).toEqual({ am: 'var(--accent)', am2: 'var(--teal)' });
    expect(glowOf('modes', { ...none, mode: '#abcdef' })).toEqual({ am: '#abcdef', am2: '#abcdef' });
  });
});

describe('Diğerleri, Raf ve Zody', () => {
  const now = 1_000_000;
  const base = { now, meters: [] as MeterState[], mode: null as ModeRun | null, shelf: 0, github: 0 };
  const meter = (endsAt: number | null) => ({ id: 1, name: 'Çay', color: '', minutes: 25, endsAt, leftMs: 60_000 }) as unknown as MeterState;
  it('yalnız hazır olan canlı değer yazar', () => {
    for (const t of ['meters', 'modes', 'shelf', 'github', 'pc', 'apps'] as Tab[]) expect(moreValue(t, base), t).toBe('');
    expect(moreValue('meters', { ...base, meters: [meter(null)] })).toBe('');
    expect(moreValue('meters', { ...base, meters: [meter(now + 11.5 * 60_000)] })).toBe('12 dk');
    expect(moreValue('modes', { ...base, mode: { minutes: 50, endsAt: now + 30 * 60_000, leftMs: 0 } as ModeRun })).toBe('30 dk');
    expect(moreValue('modes', { ...base, mode: { minutes: 0, endsAt: null, leftMs: 0 } as ModeRun })).toBe('');
    expect([moreValue('shelf', { ...base, shelf: 3 }), moreValue('github', { ...base, github: 2 })]).toEqual(['3', '2']);
  });
  it('kâğıt: en çok dört harf, renk türe göre', () => {
    expect(paperOf({ name: 'a.final.PDF', dir: false })).toEqual({ ext: 'PDF', color: 'var(--red)' });
    expect(paperOf({ name: 'x.torrent', dir: false })).toEqual({ ext: 'TORR', color: 'var(--text-3)' });
    expect(paperOf({ name: 'LICENSE', dir: false }).ext).toBe('');
    expect(paperOf({ name: 'Fotoğraflar', dir: true })).toEqual({ ext: '', color: 'var(--blue)' });
  });
  it('hazır cümleler: kapalı modülünki yok', () => {
    expect(quickSays({ agenda: true, today: true, modes: true })).toHaveLength(3);
    expect(quickSays({ agenda: false, today: false, modes: true }).map(q => q.name)).toEqual(['25 dk odaklan']);
  });
  it('hazır cümleyi Zody her dilde anlar', () => {
    const grammars = import.meta.glob<Grammar>('../src/lib/komut/??.ts', { import: 'default', eager: true });
    const words = import.meta.glob<Record<string, string>>('../src/lib/i18n/??.json', { import: 'default', eager: true });
    for (const g of Object.values(grammars)) {
      const of = (key: string) => (g.id === 'tr' ? key : words[`../src/lib/i18n/${g.id}.json`]![key]!);
      const kind = (text: string) => g.parse(text, new Date(2026, 11, 28));
      expect(kind(of(g.id === 'tr' ? 'Bugün ne var?' : 'Bugün ne var?@@sade')), g.id).toEqual({ kind: 'ask', topic: 'today' });
      expect(kind(of('25 dk odaklan')), g.id).toEqual({ kind: 'focus', on: true });
      expect(kind(`${of('Yapılacak:')} abc`), g.id).toMatchObject({ kind: 'todo' });
    }
  });
});
