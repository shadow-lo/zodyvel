import { describe, expect, it } from 'vitest';
import type { AgentSession, CalEvent, PlanAccount } from '../src/lib/types';
import { rainLabel, skyOf } from '../src/widgets/extra';
import { aiWidget, calendarWidget, HISTORY, limitWidget, planArcs, pushHistory, sparkPath, timerSweep, type SystemRow } from '../src/widgets/model';

const NOW = new Date(2026, 11, 22, 10, 0).getTime();
const HOUR = 3_600_000;
const DAY = 24 * HOUR;

describe('aiWidget: ne kadardır', () => {
  const say = (status: AgentSession['status'], minutes: number) =>
    aiWidget([{ id: 'a', project: 'p', status, step: '', steps: [], lastSeen: NOW, statusSince: NOW - minutes * 60_000 } as unknown as AgentSession], [], NOW).rows[0]!.say;
  it('bekleyen süresiyle yazılır', () => {
    expect(say('waiting_input', 4)).toBe("4 dk'dır cevabını bekliyor");
    expect(say('waiting_approval', 130)).toBe('2 saattir onayını bekliyor');
    expect(say('waiting_input', 0)).toBe('Cevabını bekliyor');
  });
  it('biten iş geçmiş zamanda', () => {
    expect(say('done', 2)).toBe('2 dk önce bitti');
    expect(say('error', 0)).toBe('Şimdi hata verdi');
  });
});

describe('limitWidget', () => {
  const acc = (slot: 1 | 2, label: string, five: number | null, week: number | null, more: Partial<PlanAccount> = {}): PlanAccount => ({
    slot, label, dir: '', entry: 'cli', at: NOW,
    fiveHour: five === null ? null : { pct: five, resetsAt: NOW + 2 * HOUR },
    sevenDay: week === null ? null : { pct: week, resetsAt: NOW + 3.5 * DAY },
    ...more,
  });

  it('veri yoksa null', () => {
    expect(limitWidget([], NOW)).toBeNull();
    expect(limitWidget([acc(2, '', null, null)], NOW)).toBeNull();
  });
  it('hızlı harcanan pencerenin biteceği zaman', () => {
    // 3 saatte %90: kalan %10 yirmi dakikada biter.
    const w = limitWidget([acc(1, 'İş', 30, 40), acc(2, 'Kişisel', 90, 40)], NOW)!;
    expect(w.rows.map(r => r.left)).toEqual([70, 60, 10, 60]);
    expect(w.rows[2]!.say).toBe('20 dk sonra biter');
    expect(w.rows[2]!.pace).toBeCloseTo(0.4);
    expect(w.rows[0]!.say).toBe('Yenilenene kadar yeter');
    expect(w.foot).toBe('Kişisel bu hızla 20 dk sonra biter');
    expect(w.hot).toBe(true);
    expect(w.small.map(r => `${r.account} ${r.span}`)).toEqual(['İş 5 saat', 'Kişisel 5 saat']);
  });
  it('tek hesapta ad yazılmaz, küçük kart iki pencereyi gösterir', () => {
    const w = limitWidget([acc(1, 'İş', 30, 80)], NOW)!;
    expect(w.many).toBe(false);
    expect(w.small.map(r => r.span)).toEqual(['5 saat', 'Hafta']);
    expect(w.foot).toBe('Haftalık hak bu hızla 21 sa sonra biter');
  });
  it('pencerenin başında hız söylenmez', () => {
    const w = limitWidget([acc(1, '', 5, null, { fiveHour: { pct: 5, resetsAt: NOW + 5 * HOUR - 5 * 60_000 } })], NOW)!;
    expect(w.rows[0]!.burn).toBeNull();
    expect(w.hot).toBe(false);
  });
  it('biten hak, yenilenen pencere ve eski veri', () => {
    expect(limitWidget([acc(1, '', 100, null)], NOW)!.foot).toBe('5 saatlik hak bitti, 2 sa sonra yenilenir');
    expect(limitWidget([acc(1, '', 80, null, { fiveHour: { pct: 80, resetsAt: NOW - 1 } })], NOW)!.rows[0]).toMatchObject({ left: 100, reset: 'yenilendi' });
    const old = limitWidget([acc(1, '', 90, null, { at: NOW - 35 * 60_000 })], NOW)!;
    expect(old.rows[0]!.burn).toBeNull();
    expect(old.foot).toBe('Son bilinen, 35 dk önce');
  });
});

const plan = (id: number, date: string, time: string | null, minutes = 60): CalEvent => ({ id, date, time, title: `P${id}`, minutes }) as CalEvent;

describe('planArcs', () => {
  it('on iki saat içindekiler kadran derecesiyle, süren plan şimdiden', () => {
    const arcs = planArcs(NOW, [plan(1, '2026-12-22', '09:30'), plan(2, '2026-12-22', '15:00', 120), plan(3, '2026-12-22', '08:00'), plan(4, '2026-12-22', null)]);
    expect(arcs.map(a => [a.from, a.to])).toEqual([[300, 315], [90, 150]]);
  });
  it('kısa plan da görünür, 12 saatten uzak plan girmez, gece yarısı aşılır', () => {
    expect(planArcs(NOW, [plan(1, '2026-12-22', '12:00', 5)])[0]).toMatchObject({ from: 0, to: 9 });
    expect(planArcs(NOW, [plan(1, '2026-12-22', '22:30')])).toEqual([]);
    const late = new Date(2026, 11, 22, 20, 0).getTime();
    expect(planArcs(late, [plan(1, '2026-12-23', '01:00'), plan(2, '2026-12-23', '09:00')])).toMatchObject([{ from: 30, to: 60 }]);
  });
});

describe('takvim şeridi', () => {
  it('pazartesiden pazara, bugün ve dolu günler', () => {
    const w = calendarWidget(NOW, [plan(1, '2026-12-24', '10:00'), plan(2, '2026-12-22', '14:00', 90)]);
    expect(w.week.map(d => d.day)).toEqual([21, 22, 23, 24, 25, 26, 27]);
    expect(w.week.filter(d => d.today).map(d => d.day)).toEqual([22]);
    expect(w.week.filter(d => d.busy).map(d => d.day)).toEqual([22, 24]);
    expect(w.plans[0]!.length).toBe('1 sa 30 dk');
  });
});

it('timerSweep: tam tur bir saat, uzun sayaçta kendi süresi', () => {
  expect(timerSweep(25 * 60_000, 25)).toBe(150);
  expect(timerSweep(90 * 60_000, 90)).toBe(360);
  expect(timerSweep(45 * 60_000, 90)).toBe(180);
  expect(timerSweep(0, 25)).toBe(0);
});

describe('sistem grafiği', () => {
  const row = (key: string, pct: number) => ({ key, pct }) as SystemRow;
  it('son iki dakikayı tutar, kalkan satırı atar', () => {
    let past: Record<string, number[]> = {};
    for (let i = 0; i < HISTORY + 5; i++) past = pushHistory(past, [row('cpu', i), row('gpu0', 1)]);
    expect(past.cpu).toHaveLength(HISTORY);
    expect(past.cpu!.at(-1)).toBe(HISTORY + 4);
    expect(Object.keys(pushHistory(past, [row('cpu', 1)]))).toEqual(['cpu']);
  });
  it('çizgi sağ kenarda biter', () => {
    expect(sparkPath([0, 100])).toBe('M98.3 96.0L100.0 4.0');
    expect(sparkPath([50])).toMatch(/^M98\.3 50\.0L100\.0 50\.0$/);
  });
});

describe('hava: yağışın saati ve manzara', () => {
  const hours = (codes: number[]) => codes.map((code, i) => ({ time: `2026-12-22T${String((10 + i) % 24).padStart(2, '0')}:00`, temp: 10 - i, code }));
  it('başlayacağı ve dineceği saat', () => {
    expect(rainLabel(2, hours([2, 2, 2, 61]))).toBe("13:00'te yağmur");
    expect(rainLabel(2, hours([2, 2, 2, 2, 2, 2, 73]))).toBe("16:00'da kar");
    expect(rainLabel(61, hours([61, 80, 3]))).toBe("12:00'de diniyor");
    expect(rainLabel(2, hours([2, 2, 2]))).toBe('12 saat yağış yok');
    expect(rainLabel(63, hours([63, 63]))).toBe('Uzun süre dinmiyor');
    expect(rainLabel(2, [])).toBe('');
  });
  it('eğri ilk etiketten son etikete gider', () => {
    const sky = skyOf({ temp: 10, hourly: hours([0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 61]) });
    expect(sky.line.startsWith('M0 50L8 50')).toBe(true);
    expect(sky.line.endsWith('92 64L100 64')).toBe(true);
    expect(sky.rain).toEqual([92]);
    expect(sky.now).toBe(50);
  });
  it('saatlik veri yoksa düz çizgi', () => {
    expect(skyOf({ temp: 5, hourly: [] })).toMatchObject({ rain: [], line: 'M0 56L100 56' });
  });
});
