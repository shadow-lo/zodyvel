import { afterEach, describe, expect, it, vi } from 'vitest';
import { contentHeight } from '../src/dock/flyout/fit';
import { deg, hourIsDay, initial, nextHours, notifTime, throttle, tint, unreadIds, wxKind, wxWarm } from '../src/dock/flyout/widgets';
import type { Notif } from '../src/dock/flyout/widgets';

describe('hava kartı', () => {
  it('WMO kodu simge türüne', () => {
    expect(wxKind(0, true)).toBe('sun');
    expect(wxKind(1, false)).toBe('moon');
    expect(wxKind(2, true)).toBe('part-day');
    expect(wxKind(2, false)).toBe('part-night');
    expect(wxKind(3, true)).toBe('cloud');
    expect(wxKind(48, true)).toBe('fog');
    expect(wxKind(53, true)).toBe('rain');
    expect(wxKind(81, true)).toBe('rain');
    expect(wxKind(73, true)).toBe('snow');
    expect(wxKind(86, true)).toBe('snow');
    expect(wxKind(95, true)).toBe('storm');
    expect(wxKind(42, true)).toBe('cloud');
    expect(wxWarm('sun')).toBe(true);
    expect(wxWarm('part-night')).toBe(false);
  });

  it('saatlik şerit şimdiki saati atlar, 4 saat', () => {
    const hourly = ['14', '15', '16', '17', '18', '19'].map((h, i) => ({ time: `2026-12-16T${h}:00`, temp: 10 - i, code: 3 }));
    const s = nextHours(hourly);
    expect(s.map(h => h.label)).toEqual(['15:00', '16:00', '17:00', '18:00']);
    // Az veri: olduğu gibi.
    expect(nextHours(hourly.slice(0, 3)).map(h => h.label)).toEqual(['14:00', '15:00', '16:00']);
    expect(nextHours([])).toEqual([]);
  });

  it('gündüz saati ve derece', () => {
    expect(hourIsDay('2026-12-16T07:00')).toBe(true);
    expect(hourIsDay('2026-12-16T19:00')).toBe(false);
    expect(hourIsDay('2026-12-16T03:00')).toBe(false);
    expect(deg(8.6)).toBe('9°');
    expect(deg(-0.4)).toBe('0°');
    expect(deg(-3.5)).toBe('-3°');
    expect(deg(null)).toBe('–');
  });
});

describe('bildirimler', () => {
  const now = new Date(2026, 11, 16, 15, 0);
  it('saat metni', () => {
    expect(notifTime(new Date(2026, 11, 16, 9, 5).getTime(), now)).toBe('09:05');
    expect(notifTime(new Date(2026, 11, 15, 23, 59).getTime(), now)).toBe('Dün');
    expect(notifTime(new Date(2026, 11, 12, 10, 0).getTime(), now)).toMatch(/12/);
  });

  it('okunmamışlar son açılıştan sonra gelenler', () => {
    const n = (id: number, at: number): Notif => ({ id, app: 'A', aumid: '', title: 't', body: '', at });
    const list = [n(1, 300), n(2, 200), n(3, 100)];
    expect([...unreadIds(list, 150)]).toEqual([1, 2]);
    expect(unreadIds(list, null).size).toBe(0);
  });

  it('baş harf ve renk', () => {
    expect(initial(' ilk')).toBe('İ');
    expect(initial('')).toBe('?');
    expect(tint('Takvim')).toBe(tint('Takvim'));
    expect(tint('x')).toBeGreaterThanOrEqual(0);
    expect(tint('x')).toBeLessThan(5);
  });
});

describe('kaydırıcı kısıtlayıcı', () => {
  afterEach(() => {
    vi.useRealTimers();
  });

  it('ilk değer hemen, aradakiler birleşir, son değer pencere sonunda gider', () => {
    vi.useFakeTimers();
    const sent: number[] = [];
    const send = throttle((v: number) => sent.push(v), 100);
    send(1);
    send(2);
    send(3);
    expect(sent).toEqual([1]);
    vi.advanceTimersByTime(100);
    expect(sent).toEqual([1, 3]);
    vi.advanceTimersByTime(500);
    expect(sent).toEqual([1, 3]);
  });

  it('flush bekleyeni hemen gönderir', () => {
    vi.useFakeTimers();
    const sent: number[] = [];
    const send = throttle((v: number) => sent.push(v), 100);
    send(10);
    send(20);
    send.flush();
    expect(sent).toEqual([10, 20]);
    vi.advanceTimersByTime(200);
    expect(sent).toEqual([10, 20]);
    send.flush();
    expect(sent).toEqual([10, 20]);
  });
});

describe('panel boyu', () => {
  it('en alttaki çocuğun alt kenarı', () => {
    expect(contentHeight([])).toBe(0);
    expect(
      contentHeight([
        { offsetTop: 0, offsetHeight: 40, marginBottom: 12 },
        { offsetTop: 52, offsetHeight: 100, marginBottom: 0 },
        { offsetTop: 160, offsetHeight: 36, marginBottom: 4 },
      ]),
    ).toBe(200);
  });
});
