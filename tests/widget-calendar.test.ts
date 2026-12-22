import { describe, expect, it } from 'vitest';
import type { CalEvent } from '../src/lib/types';
import { calendarWidget, CAL_PLANS } from '../src/widgets/model';

const now = new Date(2026, 11, 22, 10, 0).getTime();
const plan = (id: number, date: string, time: string | null, more: Partial<CalEvent> = {}): CalEvent => ({ id, date, time, title: `Plan ${id}`, ...more }) as CalEvent;

describe('calendarWidget: sıradaki plan', () => {
  it('bugün plan varken sıradaki yazılmaz', () => {
    const w = calendarWidget(now, [plan(1, '2026-12-22', '14:00'), plan(2, '2026-12-23', '09:00')]);
    expect(w.plans.map(p => p.id)).toEqual([1]);
    expect(w.soon).toBeNull();
  });
  it('bugün bitince yarının planı gelir', () => {
    const w = calendarWidget(now, [plan(1, '2026-12-22', '08:00'), plan(2, '2026-12-23', '21:30')]);
    expect(w.plans).toEqual([]);
    expect(w.soon).toMatchObject({ id: 2, title: 'Plan 2', time: 'Yarın 21:30' });
  });
  it('daha uzak gün adıyla yazılır, gün boyu planda saat yok', () => {
    expect(calendarWidget(now, [plan(3, '2026-12-25', null)]).soon?.time).toBe('Cum');
  });
  it('bir haftadan uzak plan ve her günkü iş sıradaki sayılmaz', () => {
    expect(calendarWidget(now, [plan(4, '2027-01-20', '10:00'), plan(5, '2026-12-01', '08:00', { repeat: 'daily' })]).soon).toBeNull();
  });
  it('en çok CAL_PLANS plan', () => {
    const many = Array.from({ length: CAL_PLANS + 3 }, (_, i) => plan(i + 1, '2026-12-22', `${11 + i}:00`));
    expect(calendarWidget(now, many).plans).toHaveLength(CAL_PLANS);
  });
});
