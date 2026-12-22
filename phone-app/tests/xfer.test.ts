import { describe, expect, it } from 'vitest';
import { active, inboxTag, kind, offers, percent, sendBlock, sizeText, stageNote, whyText, xferLine } from '../src/lib/xfer';
import type { XferInfo } from '../src/lib/types';

const x = (o: Partial<XferInfo> = {}): XferInfo => ({ id: 'a', dir: 'out', name: 'IMG_4021.jpg', size: 4_800_000, done: 0, state: 'running', why: null, ...o });

describe('aktarım metinleri', () => {
  it('boyut', () => {
    expect(sizeText(512)).toBe('512 B');
    expect(sizeText(1536)).toBe('1,5 KB');
    expect(sizeText(4_800_000)).toBe('4,6 MB');
    expect(sizeText(200 * 1024 * 1024)).toBe('200 MB');
  });

  it('yüzde sınırlı', () => {
    expect(percent(x({ done: 2_400_000 }))).toBe(50);
    expect(percent(x({ size: 0 }))).toBe(0);
    expect(percent(x({ done: 9e9 }))).toBe(100);
  });

  it('satır alt yazısı yöne ve duruma göre', () => {
    expect(xferLine(x({ dir: 'out', done: 2_400_000 }))).toContain('bilgisayara gidiyor %50');
    expect(xferLine(x({ dir: 'in', done: 480_000 }))).toContain('bilgisayardan geliyor %10');
    expect(xferLine(x({ dir: 'in', state: 'offered' }))).toContain('bilgisayar göndermek istiyor');
    expect(xferLine(x({ dir: 'out', state: 'offered' }))).toContain('onay bekleniyor');
    expect(xferLine(x({ state: 'done' }))).toContain('SHA-256 ✓');
    expect(xferLine(x({ state: 'cancelled' }))).toContain('yarım dosya silindi');
    expect(xferLine(x({ dir: 'in', state: 'failed', why: 'ext' }))).toBe('Engellendi: çalıştırılabilir dosya engellendi');
    expect(xferLine(x({ state: 'failed', why: 'hash' }))).toBe('Başarısız: doğrulama tutmadı');
    expect(whyText('hiç-bilinmeyen')).toBe('hiç-bilinmeyen');
    expect(whyText(null)).toBe('bilinmeyen hata');
  });

  it('süren aktarım iptal edilebilir', () => {
    expect(active(x())).toBe(true);
    expect(active(x({ state: 'offered' }))).toBe(true);
    expect(active(x({ state: 'done' }))).toBe(false);
  });

  it('yalnız bilgisayarın kabul bekleyen teklifleri "teklif" sayılır', () => {
    const live = { xfers: [x({ id: '1', dir: 'in', state: 'offered' }), x({ id: '2', dir: 'out', state: 'offered' }), x({ id: '3', dir: 'in', state: 'running' })] };
    expect(offers(live).map((o) => o.id)).toEqual(['1']);
    expect(offers(null)).toEqual([]);
  });
});

describe('gönderme kuralı', () => {
  it('bağlı ve korumalı telefon gönderebilir', () => {
    expect(sendBlock({ link: 'connected', hw: true })).toBeNull();
    expect(sendBlock({ link: 'connected', hw: null })).toBeNull();
  });
  it('bağlı değilse ya da korumasızsa gönderilemez', () => {
    expect(sendBlock(null)).toContain('bağlı değilsin');
    expect(sendBlock({ link: 'retry', hw: true })).toContain('bağlı değilsin');
    expect(sendBlock({ link: 'connected', hw: false })).toContain('donanım korumalı değil');
  });
});

describe('hazırlama notu ve etiketler', () => {
  it('hazır + reddedilen', () => {
    expect(stageNote(2, [])).toBe('2 dosya hazır');
    expect(stageNote(1, [{ name: 'virus.exe', why: 'ext' }])).toBe('1 dosya hazır · 1 reddedildi (virus.exe: çalıştırılabilir dosya engellendi)');
    expect(stageNote(0, [])).toBe('Dosya seçilmedi.');
    expect(stageNote(0, [1, 2, 3].map((n) => ({ name: `a${n}.exe`, why: 'ext' })))).toContain('3 reddedildi');
    expect(stageNote(0, [1, 2, 3].map((n) => ({ name: `a${n}.exe`, why: 'ext' })))).toContain('…');
  });

  it('tür etiketi ve gelen kutusu satırı', () => {
    expect(kind('IMG_4021.jpg')).toBe('JPG');
    expect(kind('arsiv.tar.gz')).toBe('GZ');
    expect(kind('noext')).toBe('DOSYA');
    expect(kind('.gizli')).toBe('DOSYA');
    expect(inboxTag({ name: 'a', size: 2048, modified: Date.UTC(2026, 10, 23, 12) / 1000 })).toContain('2,0 KB');
  });
});
