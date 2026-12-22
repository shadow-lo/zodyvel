import { describe, expect, it } from 'vitest';
import { entryOf, groupsFor, GROUPS, hasSubs, locate, nextGroup, subsOf, visibleGroups, wheelStep, WHEEL_STEP, type Reach } from '../src/lib/groups';
import { TAB_IDS } from '../src/lib/tabs';

const all: Reach = { tabs: TAB_IDS, github: true, write: true };

describe('sekme grupları', () => {
  it('her sekme tam bir grupta', () => {
    for (const t of TAB_IDS) {
      expect(GROUPS.filter(g => g.subs.includes(t)), t).toHaveLength(1);
    }
  });
  it('Z5: üst çubukta sıra Zody · AI · Yapılacaklar · Medya · Gün · Araçlar', () => {
    expect(visibleGroups(all).map(g => g.title)).toEqual(['Zody', 'AI', 'Yapılacaklar', 'Medya', 'Gün', 'Araçlar']);
  });
  it('Zodymetre Gün\'de, Uygulamalar Araçlar\'da', () => {
    expect(subsOf('day', all)).toEqual(['clock', 'today', 'meters', 'agenda', 'mail']);
    expect(subsOf('todo', all)).toEqual(['todos']);
    expect(subsOf('tools', all)).toEqual(['modes', 'pc', 'apps', 'github']);
  });
  it('kapalı modülün alt sayfası ve boş grup görünmez', () => {
    const r: Reach = { tabs: ['ai', 'pc'], github: false, write: false };
    expect(visibleGroups(r).map(g => g.id)).toEqual(['zody', 'ai', 'tools']) // Z5: Zody = ilk açılan alan (AI minisi);
    expect(subsOf('tools', r)).toEqual(['pc']);
  });
  it('AI modülü kapalıyken Yaz yok', () => {
    expect(subsOf('ai', { tabs: ['shelf'], github: false, write: true })).toEqual(['shelf']);
  });
  it('GitHub ayrıntısı Araçlar grubunda sayılır', () => {
    expect(locate('ai', 'github')).toEqual({ group: 'tools', sub: 'github' });
    expect(locate('ai')).toEqual({ group: 'ai', sub: 'ai' });
    expect(locate('mail')).toEqual({ group: 'day', sub: 'mail' });
  });
  it('Medya iki alt sayfa: Çalan ve Kontroller (ikisi de müzik sekmesi)', () => {
    expect(subsOf('media', all)).toEqual(['music']);
    expect(hasSubs('media')).toBe(false);
    expect(subsOf('media', { ...all, tabs: ['ai'] })).toEqual([]);
    expect(locate('music')).toEqual({ group: 'media', sub: 'music' });
    expect(entryOf('media', all, 'music')).toBe('music');
  });
  it('gruba dokununca son açılan alt sayfa, yoksa ilki; Yaz hiç', () => {
    expect(entryOf('day', all)).toBe('clock');
    expect(entryOf('day', all, 'agenda')).toBe('agenda');
    expect(entryOf('day', { ...all, tabs: ['meters'] }, 'agenda')).toBe('meters');
    expect(entryOf('ai', all, 'write')).toBe('ai');
  });
});

describe('Kokpit teması (K1)', () => {
  const cockpit: Reach = { ...all, layout: 'cockpit' };
  it('sayfalar Kokpit · Gelenler · Bağlam · Yapılacaklar · Medya · Gün · Araçlar · Zody', () => {
    expect(visibleGroups(cockpit).map(g => g.title)).toEqual(['Kokpit', 'Gelenler', 'Bağlam', 'Yapılacaklar', 'Medya', 'Gün', 'Araçlar', 'Zody']);
  });
  it("her sekme Kokpit'te de tam bir grupta", () => {
    for (const t of TAB_IDS) expect(groupsFor('cockpit').filter(g => g.subs.includes(t)), t).toHaveLength(1);
  });
  it("AI Kokpit grubunda, Raf ve Yaz Bağlam'da (K4: Bağlam tek sayfa)", () => {
    expect(locate('ai', null, 'cockpit')).toEqual({ group: 'cockpit', sub: 'ai' });
    expect(locate('shelf', null, 'cockpit')).toEqual({ group: 'context', sub: 'shelf' });
    expect(locate('ai', 'github', 'cockpit')).toEqual({ group: 'tools', sub: 'github' });
    expect(subsOf('context', cockpit)).toEqual(['context', 'shelf', 'write']);
    expect(hasSubs('cockpit', 'cockpit')).toBe(false);
    expect(hasSubs('context', 'cockpit')).toBe(false);
    expect(locate('inbox', null, 'cockpit')).toEqual({ group: 'inbox', sub: 'inbox' });
  });
  it("Bağlam'a dokunmak hep Bağlam sayfasını açar (Raf açıkken de); AI kapalıyken Bağlam'da Yaz yok", () => {
    expect(entryOf('context', cockpit, 'shelf')).toBe('context');
    expect(subsOf('context', { ...cockpit, tabs: ['shelf'] })).toEqual(['shelf']);
    expect(visibleGroups({ tabs: ['pc'], github: false, write: true, layout: 'cockpit' }).map(g => g.id)).toEqual(['tools']);
  });
  it('Kokpit ana ekranı (K2): grup tek sayfa, AI ayrıntısı oradan; gruba dokunmak hep Kokpit', () => {
    expect(locate('cockpit', null, 'cockpit')).toEqual({ group: 'cockpit', sub: 'cockpit' });
    expect(subsOf('cockpit', cockpit)).toEqual(['cockpit', 'ai']);
    expect(entryOf('cockpit', cockpit, 'ai')).toBe('cockpit');
    expect(entryOf('cockpit', { ...cockpit, tabs: ['ai'] })).toBe('ai');
  });
  it('Zody ve Saat temalarında gruplar aynı', () => {
    expect(groupsFor('clock')).toBe(GROUPS);
    expect(groupsFor('zody')).toBe(GROUPS);
  });
});

describe('Z5 üst bar ve sekme döngüsü', () => {
  it('Zody grubu: ilk açılan alan (AI minisi) önce, sohbet ikinci; tek sayfa', () => {
    expect(subsOf('zody', all)).toEqual(['home', 'zody']);
    expect(entryOf('zody', all, 'zody')).toBe('home');
    expect(hasSubs('zody')).toBe(false);
    expect(locate('ai', null, 'zody', true)).toEqual({ group: 'zody', sub: 'home' });
    expect(locate('ai', null, 'clock', true)).toEqual({ group: 'zody', sub: 'home' });
    expect(locate('ai', null, 'zody', false)).toEqual({ group: 'ai', sub: 'ai' });
    expect(locate('zody')).toEqual({ group: 'zody', sub: 'zody' });
  });
  it('AI modülü kapalıyken Zody yalnız sohbet; Kokpit\'te ilk açılan alan Zody\'de değil', () => {
    expect(entryOf('zody', { ...all, tabs: ['zody'] })).toBe('zody');
    const cockpit: Reach = { ...all, layout: 'cockpit' };
    expect(subsOf('zody', cockpit)).toEqual(['zody']);
    expect(locate('ai', null, 'cockpit', true)).toEqual({ group: 'cockpit', sub: 'ai' });
    expect(subsOf('day', cockpit)).toEqual(['clock', 'today', 'meters', 'agenda', 'mail']);
  });
  it('Yapılacaklar modülü (Bugün) kapalıysa sekme görünmez', () => {
    expect(visibleGroups({ ...all, tabs: TAB_IDS.filter(t => t !== 'today' && t !== 'todos') }).map(g => g.id)).not.toContain('todo');
  });
  it('sırayla geçiş uçlarda sarar, bilinmeyen gruptan başa/sona', () => {
    const ids = ['zody', 'ai', 'todo'] as const;
    expect(nextGroup(ids, 'zody', 1)).toBe('ai');
    expect(nextGroup(ids, 'todo', 1)).toBe('zody');
    expect(nextGroup(ids, 'zody', -1)).toBe('todo');
    expect(nextGroup(ids, 'media', 1)).toBe('zody');
    expect(nextGroup(ids, 'media', -1)).toBe('todo');
    expect(nextGroup([], 'zody', 1)).toBeNull();
  });
  it('tekerlek: küçük adımlar birikir, eşikte tek adım; ters yön birikimi siler', () => {
    expect(wheelStep(0, 100)).toEqual({ acc: 0, dir: 1 });
    expect(wheelStep(0, -120)).toEqual({ acc: 0, dir: -1 });
    let s = wheelStep(0, 20);
    expect(s.dir).toBe(0);
    s = wheelStep(s.acc, 20);
    s = wheelStep(s.acc, WHEEL_STEP - 40);
    expect(s).toEqual({ acc: 0, dir: 1 });
    expect(wheelStep(50, -10)).toEqual({ acc: -10, dir: 0 });
  });
});
