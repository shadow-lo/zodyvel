import { describe, expect, it } from 'vitest';
import { bumpDone, isMorning, morningNote, yesterdayCount, type MorningInput } from '../src/lib/morning';
import type { CalEvent } from '../src/lib/types';

const at = (h: number, m = 0) => new Date(2026, 11, 1, h, m);
const ev = (id: number, time: string | null, title: string, date = '2026-12-01'): CalEvent => ({ id, date, time, title });
const base = (over: Partial<MorningInput> = {}): MorningInput => ({
  now: at(8),
  events: null,
  todos: null,
  unread: null,
  battery: null,
  doneYesterday: null,
  ...over,
});

describe('sabah notu', () => {
  it('yalnız 06:00–11:00 arasında', () => {
    expect(isMorning(at(5, 59))).toBe(false);
    expect(isMorning(at(6))).toBe(true);
    expect(isMorning(at(10, 59))).toBe(true);
    expect(isMorning(at(11))).toBe(false);
  });

  it('veri yoksa yalnız selam, satır yok', () => {
    expect(morningNote(base())).toEqual({ headline: 'Günaydın.', lines: [] });
  });

  it('ilk iş saati geçmemiş ilk saatli plan', () => {
    const note = morningNote(base({ events: [ev(1, '07:00', 'Koşu'), ev(2, '10:30', 'Tasarım toplantısı'), ev(3, null, 'Fatura'), ev(4, '09:00', 'Başka gün', '2026-12-02')] }));
    expect(note.headline).toBe('Günaydın. Bugün 3 işin var, ilki 10:30.');
    expect(note.lines).toEqual([{ key: 'first', label: 'İlk iş', value: '10:30 · Tasarım toplantısı' }]);
  });

  it('saatli iş kalmadıysa gün boyu plan', () => {
    const note = morningNote(base({ events: [ev(1, '07:00', 'Koşu'), ev(3, null, 'Fatura')] }));
    expect(note.headline).toBe('Günaydın. Bugün 2 işin var.');
    expect(note.lines[0]?.value).toBe('Gün boyu · Fatura');
  });

  it('görev, posta, pil ve dün satırları; sıfırlar çıkmaz', () => {
    const note = morningNote(
      base({
        todos: [
          { id: 1, text: 'a', done: false, tag: '' },
          { id: 2, text: 'b', done: true, tag: '' },
        ],
        unread: 5,
        battery: { percent: 63.6, plugged: true, charging: true, saver: false, minutesLeft: null },
        doneYesterday: 4,
      }),
    );
    expect(note.lines.map(l => l.value)).toEqual(['1 açık', '5 okunmamış', '%64 · şarjda', '4 AI görevi bitti']);
    const empty = morningNote(base({ todos: [{ id: 1, text: 'a', done: true, tag: '' }], unread: 0, doneYesterday: 0 }));
    expect(empty.lines).toEqual([]);
  });

  it('sayaç yalnız bugünü ve dünü tutar', () => {
    let days = bumpDone({ '2026-11-28': 9 }, at(9));
    days = bumpDone(days, at(10));
    expect(days).toEqual({ '2026-12-01': 2 });
    const next = new Date(2026, 11, 2, 8);
    expect(yesterdayCount(days, next)).toBe(2);
    expect(bumpDone(days, next)).toEqual({ '2026-12-01': 2, '2026-12-02': 1 });
  });
});
