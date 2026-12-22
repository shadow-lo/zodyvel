import { describe, expect, it } from 'vitest';
import { agentsTitle, dailyGreetingDue, greetWord, helloInfo, markSetup, PEEK_SHORT_MS, PEEK_WAVE_MS, SETUP_LIST, SETUP_ROWS, setupDot, setupState, WAVE_COOLDOWN_MS, peekPlan, startupGreeting, tourSteps } from '../src/lib/peek';
import { WINDOW, OVERSHOOT } from '../src/island/levels';

const base = { enabled: true, click: false, reduceMotion: false, notice: false, lastWaveAt: null, now: 1_000_000 };

describe('peek', () => {
  it('ilk gelişte el sallar, mini selam bitince açılır', () => {
    expect(peekPlan(base)).toEqual({ peek: true, wave: true, holdMs: PEEK_WAVE_MS });
  });

  it('yakın zamanda selam verdiyse yalnız kafa görünür, mini çabuk açılır', () => {
    expect(peekPlan({ ...base, lastWaveAt: base.now - 10_000 })).toEqual({ peek: true, wave: false, holdMs: PEEK_SHORT_MS });
    expect(peekPlan({ ...base, lastWaveAt: base.now - WAVE_COOLDOWN_MS })).toMatchObject({ peek: true, wave: true });
  });

  it('ayar kapalı, hareket azaltılmış ya da şerit bildirimdeyse doğrudan mini', () => {
    expect(peekPlan({ ...base, enabled: false })).toEqual({ peek: false });
    expect(peekPlan({ ...base, reduceMotion: true })).toEqual({ peek: false });
    expect(peekPlan({ ...base, notice: true })).toEqual({ peek: false });
  });
});

describe('tıklayınca aç kipi', () => {
  it('peek kendiliğinden mini açmaz; selam ayarı kapalı ya da hareket azaltılmış olsa da Zody çıkar', () => {
    const click = { ...base, click: true };
    expect(peekPlan(click)).toEqual({ peek: true, wave: true, holdMs: null });
    expect(peekPlan({ ...click, enabled: false, lastWaveAt: base.now - 10_000 })).toEqual({ peek: true, wave: false, holdMs: null });
    expect(peekPlan({ ...click, reduceMotion: true })).toEqual({ peek: true, wave: false, holdMs: null });
  });

  it('bildirim varken peek yok: şeridin kendisine tıklanır', () => {
    expect(peekPlan({ ...base, click: true, notice: true })).toEqual({ peek: false });
  });
});

describe('karşılama', () => {
  it('ilk açılışta tur, sonra kısa selam; hareket azaltılmışsa selam yok ama tur var', () => {
    expect(startupGreeting({ welcomed: false, greet: true, reduceMotion: false })).toBe('oobe');
    expect(startupGreeting({ welcomed: false, greet: false, reduceMotion: true })).toBe('oobe');
    expect(startupGreeting({ welcomed: true, greet: true, reduceMotion: false })).toBe('hello');
    expect(startupGreeting({ welcomed: true, greet: true, reduceMotion: true })).toBeNull();
    expect(startupGreeting({ welcomed: true, greet: false, reduceMotion: false })).toBeNull();
  });


  it('tur üç adım (K2); kullanıcının kısayollarını anlatır, boş kısayol cümlesi atlanır', () => {
    const steps = tourSteps({ toggle: 'Ctrl+Alt+Z', approve: 'Ctrl+Alt+Enter', deny: 'Ctrl+Alt+Backspace' });
    expect(steps).toHaveLength(3);
    expect(steps.map(s => s.eyebrow)).toEqual(['Tanışalım', 'Açmak', 'Karar vermek']);
    expect(steps[2]?.text).toContain('Ctrl+Alt+Enter onaylar, Ctrl+Alt+Backspace reddeder.');
    expect(steps[1]?.text).toContain('Ctrl+Alt+Z açıp kapatır.');
    const bare = tourSteps({ toggle: '', approve: '', deny: '' });
    expect(bare[2]?.text).not.toContain('onaylar');
    expect(bare[1]?.text.endsWith('ayrıntı.')).toBe(true);
    // Sekmeler: mini yok, panel doğrudan açılır; sabitlenenler altta.
    const flat = tourSteps({ toggle: 'Ctrl+Alt+Z', approve: '', deny: '' }, true);
    expect(flat[1]?.text).toContain('Panel açılır');
    expect(flat[1]?.text).not.toContain('Küçük görünüm');
    expect(flat[1]?.text.length).toBeLessThanOrEqual(140);
  });

  it('renk alanı yalnız onay adımında; her adımın Zody ruh hâli var; tur kısa kalır', () => {
    const steps = tourSteps({ toggle: 'Ctrl+Alt+Z', approve: 'Ctrl+Alt+Enter', deny: 'Ctrl+Alt+Backspace' });
    expect(steps.map(s => s.field)).toEqual([null, null, 'approval']);
    expect(steps.every(s => s.mood)).toBe(true);
    expect(steps.every(s => s.text.length <= 140)).toBe(true);
  });

  it('selam günün saatine göre; yanında tek bilgi: önce onay, sonra sıradaki plan', () => {
    expect(greetWord(8)).toBe('Günaydın');
    expect(greetWord(13)).toBe('İyi günler');
    expect(greetWord(19)).toBe('İyi akşamlar');
    expect(greetWord(2)).toBe('İyi geceler');
    const next = { time: '15:00', title: 'Toplantı' };
    expect(helloInfo({ approvals: 1, next })).toBe('Bir onay bekliyor');
    expect(helloInfo({ approvals: 3, next })).toBe('3 onay bekliyor');
    expect(helloInfo({ approvals: 0, next })).toBe('15:00 Toplantı');
    expect(helloInfo({ approvals: 0, next: null })).toBeNull();
  });
});

describe('Kokpit karşılaması (K5)', () => {
  it('Kokpit temasında ilk açılış uyanışla başlar; Zody ve Saat doğrudan tur', () => {
    const fresh = { welcomed: false, greet: true, reduceMotion: false };
    expect(startupGreeting(fresh, true)).toBe('wake');
    expect(startupGreeting(fresh, false)).toBe('oobe');
    expect(startupGreeting({ ...fresh, welcomed: true }, true)).toBe('hello');
  });

  it('kurulum listesi: dört satır, sıra serbest; ad ya da bağlı ajan satırı kendiliğinden bitirir', () => {
    expect(SETUP_ROWS).toEqual(['name', 'agents', 'practice', 'reveal']);
    const empty = setupState({ rows: [], name: '', linked: false });
    expect(empty.count).toBe(0);
    expect(empty.first).toBe('name');
    const some = setupState({ rows: ['practice'], name: ' Deniz ', linked: false });
    expect(some.done).toEqual({ name: true, agents: false, practice: true, reveal: false });
    expect(some.count).toBe(2);
    expect(some.first).toBe('agents');
    const all = setupState({ rows: ['reveal', 'practice'], name: '', linked: true });
    expect(all.done.name).toBe(false);
    expect(setupState({ rows: ['name', 'reveal', 'practice'], name: '', linked: true }).complete).toBe(true);
    expect(setupState({ rows: ['name', 'reveal', 'practice'], name: '', linked: true }).first).toBeNull();
    expect(markSetup(['name'], 'name')).toEqual(['name']);
    expect(markSetup(['name'], 'reveal')).toEqual(['name', 'reveal']);
  });

  it("mor nokta yalnız Kokpit'te, yarım kalmış kurulumda", () => {
    expect(setupDot({ pending: true, complete: false, cockpit: true })).toBe(true);
    expect(setupDot({ pending: true, complete: true, cockpit: true })).toBe(false);
    expect(setupDot({ pending: false, complete: false, cockpit: true })).toBe(false);
    expect(setupDot({ pending: true, complete: false, cockpit: false })).toBe(false);
  });

  it('kurulum listesi taşmayla birlikte pencereye sığar', () => {
    expect(SETUP_LIST.w + OVERSHOOT.w).toBeLessThanOrEqual(WINDOW.w);
    expect(SETUP_LIST.h + OVERSHOOT.h).toBeLessThanOrEqual(WINDOW.h);
  });

  it('ajan başlığı ve günlük selamın gün kararı', () => {
    expect(agentsTitle(0)).toBe('Henüz ajan bulamadım.');
    expect(agentsTitle(1)).toBe('Bilgisayarında bir ajan buldum.');
    expect(agentsTitle(2)).toBe('Bilgisayarında 2 ajan buldum.');
    expect(dailyGreetingDue('', '2026-12-05')).toBe(true);
    expect(dailyGreetingDue('2026-12-04', '2026-12-05')).toBe(true);
    expect(dailyGreetingDue('2026-12-05', '2026-12-05')).toBe(false);
  });
});
