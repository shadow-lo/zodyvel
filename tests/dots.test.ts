import { describe, expect, it } from 'vitest';
import {
  DONE_HOLD_MS,
  DOT_COUNT,
  DOT_LABEL,
  DOT_STATES,
  dotRows,
  dotStep,
  dotTarget,
  dotWake,
  DOTS_START,
  faceMood,
  limitLevel,
  litCount,
  LOOPING,
  WORK_SETTLE_MS,
  type DotInput,
} from '../src/lib/dots';
import { themeOf } from '../src/lib/theme';

const calm: DotInput = { approvals: 0, errors: false, working: 0, busy: 0, done: false, notice: null, asleep: false, limits: [] };

describe('dotTarget', () => {
  it('boştayken bekliyor, uykuda uyku', () => {
    expect(dotTarget(calm)).toBe('bekliyor');
    expect(dotTarget({ ...calm, asleep: true })).toBe('uyku');
  });

  it('öncelik: onay > hata > limite takıldı > çalışıyor > düşünüyor > bildirim > bitti > limit azaldı', () => {
    const all: DotInput = { approvals: 1, errors: true, working: 2, busy: 1, done: true, notice: 'idle', asleep: true, limits: [0, 80] };
    expect(dotTarget(all)).toBe('onay');
    expect(dotTarget({ ...all, approvals: 0 })).toBe('hata');
    expect(dotTarget({ ...all, approvals: 0, errors: false })).toBe('limit');
    expect(dotTarget({ ...all, approvals: 0, errors: false, limits: [80] })).toBe('calisiyor');
    expect(dotTarget({ ...all, approvals: 0, errors: false, limits: [80], busy: 0 })).toBe('dusunuyor');
    expect(dotTarget({ ...calm, notice: 'idle', done: true })).toBe('bildirim');
    expect(dotTarget({ ...calm, done: true, limits: [10] })).toBe('bitti');
    expect(dotTarget({ ...calm, limits: [10], asleep: true })).toBe('limit');
  });

  it('ses: dinlerken her şeyin önünde, yazıya çevirirken düşünüyor (S1b)', () => {
    const all: DotInput = { approvals: 1, errors: true, working: 2, busy: 1, done: true, notice: 'attention', asleep: true, limits: [0], voice: 'listening' };
    expect(dotTarget(all)).toBe('dinliyor');
    expect(dotTarget({ ...all, voice: 'thinking' })).toBe('dusunuyor');
    expect(dotTarget({ ...all, voice: null })).toBe('onay');
    expect(dotTarget({ ...calm, voice: 'listening' })).toBe('dinliyor');
    expect(LOOPING.has('dinliyor')).toBe(false);
    expect(DOT_LABEL.dinliyor).toMatch(/mikrofon/);
  });

  it('bildirimin hâli kendi durumuna gider', () => {
    expect(dotTarget({ ...calm, notice: 'attention' })).toBe('onay');
    expect(dotTarget({ ...calm, notice: 'error' })).toBe('hata');
    expect(dotTarget({ ...calm, notice: 'done' })).toBe('bitti');
    expect(dotTarget({ ...calm, notice: 'music' })).toBe('bildirim');
    expect(dotTarget({ ...calm, notice: 'sleep' })).toBe('bekliyor');
  });

  it('limit azaldıysa yalnız LIMIT_LOW ve altında; bilinmeyen limit sayılmaz', () => {
    expect(dotTarget({ ...calm, limits: [21] })).toBe('bekliyor');
    expect(dotTarget({ ...calm, limits: [20] })).toBe('limit');
    expect(dotTarget({ ...calm, limits: [null, Number.NaN] })).toBe('bekliyor');
    expect(dotTarget({ ...calm, limits: [null, 5] })).toBe('limit');
  });
});

describe('dotStep', () => {
  it('hedefe geçer; değişmezse aynı nesne döner', () => {
    const m = dotStep(DOTS_START, 'calisiyor', 100);
    expect(m).toEqual({ state: 'calisiyor', since: 100, spent: false });
    expect(dotStep(m, 'calisiyor', 500)).toBe(m);
    expect(dotStep(DOTS_START, 'bekliyor', 9)).toBe(DOTS_START);
  });

  it('bitti DONE_HOLD_MS gülümser, sonra beklemeye döner ve aynı bitişte yeniden oynamaz', () => {
    const a = dotStep(DOTS_START, 'bitti', 1000);
    expect(a.state).toBe('bitti');
    expect(dotWake(a)).toBe(1000 + DONE_HOLD_MS);
    expect(dotStep(a, 'bitti', 1000 + DONE_HOLD_MS - 1)).toBe(a);
    const b = dotStep(a, 'bitti', 1000 + DONE_HOLD_MS);
    expect(b).toEqual({ state: 'bekliyor', since: 1000 + DONE_HOLD_MS, spent: true });
    expect(dotWake(b)).toBeNull();
    expect(dotStep(b, 'bitti', 99_999)).toBe(b);
  });

  it('başka duruma geçince yeni bitiş yine gülümser', () => {
    const spent = { state: 'bekliyor' as const, since: 0, spent: true };
    const work = dotStep(spent, 'calisiyor', 10);
    expect(work.spent).toBe(false);
    expect(dotStep(work, 'bitti', 20).state).toBe('bitti');
    const idle = dotStep(spent, 'bekliyor', 30);
    expect(idle).toEqual({ state: 'bekliyor', since: 0, spent: false });
  });

  it('çalışıyor düşünüyor\'a WORK_SETTLE_MS sonra iner; araçlar arası kısa düşünmede titremez', () => {
    const work = dotStep(DOTS_START, 'calisiyor', 0);
    const wait = dotStep(work, 'dusunuyor', 1000);
    expect(wait.state).toBe('calisiyor');
    expect(wait.since).toBe(0);
    expect(dotWake(wait)).toBe(1000 + WORK_SETTLE_MS);
    // Hedef aynı kaldıkça bekleme baştan başlamaz.
    expect(dotStep(wait, 'dusunuyor', 2000)).toBe(wait);
    // Süre dolmadan yeni araç: çalışıyor sürer, bekleme düşer, zamanlayıcı yok.
    const again = dotStep(wait, 'calisiyor', 2500);
    expect(again).toEqual({ state: 'calisiyor', since: 0, spent: false });
    expect(dotWake(again)).toBeNull();
    // Süre dolunca iner.
    const think = dotStep(wait, 'dusunuyor', 1000 + WORK_SETTLE_MS);
    expect(think).toEqual({ state: 'dusunuyor', since: 1000 + WORK_SETTLE_MS, spent: false });
    // Düşünüyor'dan çalışıyor'a ve çalışıyor'dan başka bir duruma (onay) hemen geçer.
    expect(dotStep(think, 'calisiyor', 7000).state).toBe('calisiyor');
    expect(dotStep(wait, 'onay', 1100)).toEqual({ state: 'onay', since: 1100, spent: false });
  });

  it('bitti dışında zamanlayıcı istenmez', () => {
    for (const s of DOT_STATES.filter(x => x !== 'bitti')) expect(dotWake({ state: s, since: 5, spent: false })).toBeNull();
  });
});

describe('limit noktaları', () => {
  it('yanan nokta = kalan yüzde (5 nokta = %100, 1 nokta = %1–20)', () => {
    expect(litCount(100)).toBe(5);
    expect(litCount(81)).toBe(5);
    expect(litCount(80)).toBe(4);
    expect(litCount(20)).toBe(1);
    expect(litCount(1)).toBe(1);
    expect(litCount(0)).toBe(0);
    expect(litCount(-4)).toBe(0);
    expect(litCount(250)).toBe(DOT_COUNT);
    expect(litCount(Number.NaN)).toBe(0);
  });

  it('seviye: beyaz > %40, sarı > %15, kırmızı', () => {
    expect(limitLevel(64)).toBe('ok');
    expect(limitLevel(40)).toBe('low');
    expect(limitLevel(18)).toBe('low');
    expect(limitLevel(15)).toBe('empty');
  });

  it('iki sıra = iki hesap, yalnız limitte ve temada iki sıra varsa', () => {
    expect(dotRows('limit', [64, 18], 2)).toEqual([
      { lit: 4, level: 'ok' },
      { lit: 1, level: 'low' },
    ]);
    expect(dotRows('limit', [64, 18], 1)).toHaveLength(1);
    expect(dotRows('limit', [null, 18], 2)).toEqual([{ lit: 1, level: 'low' }]);
    expect(dotRows('calisiyor', [64, 18], 2)).toEqual([{ lit: 5, level: 'ok' }]);
    expect(dotRows('limit', [], 2)).toEqual([{ lit: 5, level: 'ok' }]);
  });
});

describe('Dots kuralları', () => {
  it('yalnız düşünürken ve çalışırken döngü var (boşta 0 kare)', () => {
    expect([...LOOPING].sort()).toEqual(['calisiyor', 'dusunuyor']);
  });

  it('Zody yüzü: bitince gülümseme, uykuda kapalı göz', () => {
    expect(faceMood('bitti')).toBe('done');
    expect(faceMood('uyku')).toBe('sleep');
    expect(faceMood('bekliyor')).toBe('idle');
    expect(faceMood('hata')).toBe('error');
  });

  it('yalnız arka plan işi beklenirken noktalar yanar ama kıpırdamaz; çalışan oturum önce gelir', () => {
    expect(dotTarget({ ...calm, holding: 1, notice: 'done', asleep: true })).toBe('arkada');
    expect(dotTarget({ ...calm, holding: 1, working: 1 })).toBe('dusunuyor');
    expect(dotTarget({ ...calm, holding: 1, approvals: 1 })).toBe('onay');
    expect(LOOPING.has('arkada')).toBe(false);
    expect(faceMood('arkada')).toBe('working');
  });

  it('her durumun etiketi var, etiketlerde içerik yok', () => {
    for (const s of DOT_STATES) expect(DOT_LABEL[s]).toBeTruthy();
    expect(DOT_STATES).toHaveLength(11);
  });

  it('Zody teması Dots yerini verir; Saat ve Kokpit ondan türer', () => {
    expect(themeOf('zody').dots).toEqual({ kind: 'pulse', count: 5, rows: 2, blink: true, smile: true });
    expect(themeOf('clock').dots?.rows).toBe(2);
  });
});

describe('çentikte noktalar yalnız AI çalışırken (17.12.2026)', () => {
  it('düşünüyor/çalışıyor/onay/hata: noktalar; boşta, uykuda, limitte, bitince: yalnız gözler', async () => {
    const { NOTCH_DOTS } = await import('../src/lib/dots');
    expect([...NOTCH_DOTS].sort()).toEqual(['arkada', 'calisiyor', 'dusunuyor', 'hata', 'onay']);
    for (const s of ['uyku', 'bekliyor', 'bildirim', 'bitti', 'limit'] as const) expect(NOTCH_DOTS.has(s), s).toBe(false);
  });

  it('hapın sol bölgesi AI çalışmıyorken adayı olağan sekmesinde açar (home), noktaları çizmez', async () => {
    const { readFileSync } = await import('node:fs');
    const notch = readFileSync('src/island/parts/Notch.svelte', 'utf8');
    expect(notch).toContain("aiLive ? (view.bubbles.find(b => b.kind === 'working') ?? 'ai') : 'home'");
    expect(notch).toContain('live dots={aiLive}');
  });
});
