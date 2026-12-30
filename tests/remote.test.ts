import { describe, expect, it } from 'vitest';
import { canRemove, canStart, cleanTask, clock, defaultChosen, refreshChosen, toggleChosen, minuteOptions, remoteSize, remoteView, stepOptions, type RemoteState } from '../src/lib/remote';
import { computerTaskHint } from '../src/lib/commands';

const state = (over: Partial<RemoteState> = {}): RemoteState => ({
  active: true,
  state: 'running',
  pauseReason: null,
  pauseDetail: null,
  step: 12,
  stepLimit: 50,
  remainingMs: 600_000 - 42_000,
  limitMs: 600_000,
  allowed: ['chrome'],
  end: null,
  endDetail: null,
  ...over,
});

describe('clock', () => {
  it('dakika:saniye yazar', () => {
    expect(clock(0)).toBe('0:00');
    expect(clock(42_000)).toBe('0:42');
    expect(clock(125_000)).toBe('2:05');
    expect(clock(-5)).toBe('0:00');
  });
});

describe('remoteView', () => {
  it('görev yokken ya da etkin değilken görünüm yok', () => {
    expect(remoteView(null, false, 0, 0)).toBeNull();
    expect(remoteView(state({ active: false }), false, 0, 0)).toBeNull();
  });

  it('çalışırken sayaç olay anından sonra ilerler ve sınırı aşmaz', () => {
    const v = remoteView(state(), false, 10_000, 0);
    expect(v).toMatchObject({ kind: 'running', tone: 'violet', face: 'working', title: 'Zody kontrolde', detail: '12 / 50' });
    expect(v?.elapsedMs).toBe(52_000);
    expect(remoteView(state(), false, 10_000_000, 0)?.elapsedMs).toBe(600_000);
  });

  it('girdi duraklamasında süre donar, 30 sn cevap geri sayımı vardır', () => {
    const s = state({ state: 'paused', pauseReason: 'input' });
    const v = remoteView(s, false, 12_000, 0);
    expect(v).toMatchObject({ kind: 'input', tone: 'amber', title: 'Fareyi oynattın, durdum. Devam edeyim mi?', elapsedMs: 42_000, answerMs: 18_000 });
    expect(remoteView(s, false, 99_000, 0)?.answerMs).toBe(0);
  });

  it('liste dışı uygulama ve hassas ekran kartları nedeni söyler', () => {
    const app = remoteView(state({ state: 'paused', pauseReason: 'app', pauseDetail: 'sndvol' }), false, 0, 0);
    expect(app?.kind).toBe('app');
    expect(app?.detail).toContain('sndvol');
    const card = remoteView(state({ state: 'paused', pauseReason: 'card', pauseDetail: 'ödeme' }), false, 0, 0);
    expect(card?.kind).toBe('card');
    expect(card?.detail).toContain('ödeme');
  });

  it('bitiş kartı yalnız gösterilirken vardır ve süre/adım yazar', () => {
    const s = state({ state: 'ended', end: 'done', step: 23, remainingMs: 600_000 - 114_000 });
    expect(remoteView(s, false, 0, 0)).toBeNull();
    expect(remoteView(s, true, 0, 0)).toMatchObject({ kind: 'ended', tone: 'green', face: 'done', title: 'Görev bitti', detail: '1:54 · 23 adım' });
  });

  it('her bitiş nedeninin kendi rengi var', () => {
    const tone = (end: RemoteState['end'], endDetail: string | null = null) => remoteView(state({ state: 'ended', end, endDetail }), true, 0, 0);
    expect(tone('user')?.tone).toBe('gray');
    expect(tone('emergency')?.tone).toBe('gray');
    expect(tone('timeout')?.tone).toBe('gray');
    expect(tone('time')?.tone).toBe('amber');
    expect(tone('steps')?.tone).toBe('amber');
    expect(tone('blocked', 'engelli uygulama: keepass')?.tone).toBe('red');
    expect(tone('blocked', 'engelli uygulama: keepass')?.detail).toContain('keepass');
    expect(tone('error', 'hata')?.tone).toBe('red');
  });

  it('boyutlar: çalışırken ince hap, diğerlerinde düğmeli kart', () => {
    expect(remoteSize(remoteView(state(), false, 0, 0)!)).toEqual({ w: 330, h: 36 });
    expect(remoteSize(remoteView(state({ state: 'paused', pauseReason: 'input' }), false, 0, 0)!).h).toBeGreaterThan(100);
  });
});

describe('görev kartı', () => {
  it('sınır seçenekleri yalnız aşağı iner, üst sınırı aşmaz', () => {
    expect(minuteOptions({ minMinutes: 2, maxMinutes: 10 })).toEqual([10, 5, 4, 3, 2]);
    expect(stepOptions({ minSteps: 10, maxSteps: 50 })).toEqual([50, 40, 30, 20, 10]);
  });

  it('çipler: varsayılan yalnız ilk aday, aç/kapa, en az bir seçili, adaylar dışına ekleme yok', () => {
    const adaylar = [{ exe: 'chrome', title: '' }, { exe: 'code', title: '' }];
    expect(defaultChosen(adaylar)).toEqual(['chrome']);
    expect(defaultChosen([])).toEqual([]);
    expect(toggleChosen(['chrome'], 'code', adaylar)).toEqual(['chrome', 'code']);
    expect(toggleChosen(['chrome', 'code'], 'chrome', adaylar)).toEqual(['code']);
    expect(toggleChosen(['chrome'], 'chrome', adaylar)).toEqual(['chrome']);
    expect(toggleChosen(['chrome'], 'cmd', adaylar)).toEqual(['chrome']);
  });

  it('metin tek satır ve 300 karakter', () => {
    expect(cleanTask('  YouTube\n  aç  ')).toBe('YouTube aç');
    expect(cleanTask('a'.repeat(500))).toHaveLength(300);
  });

  it('başlatma: metin, en az bir uygulama ve kullanılabilir Uzaktan Kontrol gerekir', () => {
    const on = { enabled: true };
    expect(canStart('aç', ['chrome'], on)).toBe(true);
    expect(canStart('  ', ['chrome'], on)).toBe(false);
    expect(canStart('aç', [], on)).toBe(false);
    expect(canStart('aç', ['chrome'], { enabled: false })).toBe(false);
    expect(canStart('aç', ['chrome'], null)).toBe(false);
  });

  it('çip çıkarma: en az biri kalır', () => {
    expect(canRemove(['chrome', 'code'])).toBe(true);
    expect(canRemove(['chrome'])).toBe(false);
  });
});

describe('refreshChosen', () => {
  const c = (...e: string[]) => e.map(exe => ({ exe, title: '' }));
  it('kapanan düşer, yeni açılan seçili gelmez', () => {
    expect(refreshChosen(['chrome', 'code'], c('chrome', 'notepad'))).toEqual(['chrome']);
  });
  it('hiç kalmazsa ilk aday', () => {
    expect(refreshChosen(['code'], c('notepad', 'chrome'))).toEqual(['notepad']);
    expect(refreshChosen(['code'], [])).toEqual([]);
  });
});

describe('computerTaskHint', () => {
  it('bilgisayar kontrolü isteklerini yakalar', () => {
    for (const t of ["YouTube'da Interstellar'ı aç ve tam ekran yap", "Not Defteri'ni aç ve içine merhaba yaz", 'ekranda şuna tıkla', 'bilgisayarı kullan', "Chrome'u aç ve sonra arama kutusuna tıkla"]) {
      expect(computerTaskHint(t), t).toBe(true);
    }
  });
  it('sıradan sohbeti yakalamaz', () => {
    for (const t of ['saat kaç', 'müziği durdur', 'yarın toplantı ekle', "YouTube'da lofi ara", 'selam']) {
      expect(computerTaskHint(t), t).toBe(false);
    }
  });
});
