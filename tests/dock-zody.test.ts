import { describe, expect, it } from 'vitest';
import { dockZody, EMPTY_ZODY, greeting, NEXT_MAX, ZODY_DOTS, zodyKey, zodyLine, zodyTitle } from '../src/dock/zody';
import type { AgentStatus } from '../src/lib/types';

const a = (status: AgentStatus, lastSeen = 0) => ({ status, lastSeen });

describe('dock Zody modülü', () => {
  it('boşta: nokta yok, adayı aç der', () => {
    const z = dockZody([], 0, false);
    expect(z).toEqual(EMPTY_ZODY);
    expect(zodyTitle(z)).toBe('Zody · adayı aç');
  });

  it('en acil solda, en çok sınır kadar nokta', () => {
    const z = dockZody([a('running', 5), a('done', 9), a('waiting_approval', 1), a('running', 8), a('error', 2), a('waiting_input', 3)], 0, false);
    expect(z.dots).toHaveLength(ZODY_DOTS);
    expect(z.dots[0]).toBe('waiting_approval');
    expect(z.dots[1]).toBe('error');
    expect(z.sessions).toBe(6);
    expect(z.state).toBe('approval');
  });

  it('durum önceliği: onay > hata > çalışıyor > bitti', () => {
    expect(dockZody([a('running')], 1, false).state).toBe('approval');
    expect(dockZody([a('running'), a('error')], 0, false).state).toBe('error');
    expect(dockZody([a('running'), a('done')], 0, false).state).toBe('working');
    expect(dockZody([a('done')], 0, false).state).toBe('done');
    expect(dockZody([a('waiting_input')], 0, false).state).toBe('idle');
  });

  it('açıklama', () => {
    expect(zodyTitle(dockZody([a('running'), a('running')], 0, true))).toBe('Zody · 2 oturum çalışıyor · müzik çalıyor');
    expect(zodyTitle(dockZody([a('waiting_approval')], 1, false))).toBe('Zody · 1 onay bekliyor');
    expect(zodyTitle(dockZody([a('done')], 0, false))).toBe('Zody · 1 oturum');
  });

  it('Çubuk yazısı: öncelik ve selam', () => {
    expect(zodyLine(dockZody([a('running')], 2, false), 10)).toBe('2 onay bekliyor');
    expect(zodyLine(dockZody([a('waiting_approval')], 0, false), 10)).toBe('Onay bekliyor');
    expect(zodyLine(dockZody([a('error'), a('running')], 0, false), 10)).toBe('Bir işte hata var');
    expect(zodyLine(dockZody([a('running'), a('running')], 0, false, { time: '15:00', title: 'x' }), 10)).toBe('2 iş çalışıyor');
    expect(zodyLine(dockZody([], 0, true, { time: '15:00', title: 'Toplantı' }), 10)).toBe('Sıradaki: 15:00 Toplantı');
    expect(zodyLine(dockZody([a('done')], 0, false), 10)).toBe('İş bitti');
    expect(zodyLine(dockZody([], 0, true), 10)).toBe('Müzik çalıyor');
    expect(zodyLine(EMPTY_ZODY, 9)).toBe('Günaydın');
    expect([greeting(14), greeting(20), greeting(2)]).toEqual(['İyi günler', 'İyi akşamlar', 'İyi geceler']);
    const long = dockZody([], 0, false, { time: '09:00', title: 'Çok uzun bir toplantı başlığı burada devam ediyor' });
    expect(long.next!.length).toBe(NEXT_MAX);
    expect(long.next!.endsWith('…')).toBe(true);
  });

  it('anahtar yalnız görünen şey değişince değişir', () => {
    const one = dockZody([a('running', 1)], 0, false);
    const later = dockZody([a('running', 99)], 0, false);
    expect(zodyKey(one)).toBe(zodyKey(later));
    expect(zodyKey(one)).not.toBe(zodyKey(dockZody([a('done', 1)], 0, false)));
  });
});
