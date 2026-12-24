import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import type { MeterState, PlanAccount } from '../src/lib/types';
import { usageSpans } from '../src/lib/usage';
import { changesCard, limitCard, systemBars, timerCard, workCard, type Changes } from '../src/start/cards';

const now = new Date(2026, 11, 24, 12, 0).getTime();
const MIN = 60_000;
const account = (slot: 1 | 2, label: string, five: number, week: number): PlanAccount => ({ slot, label, dir: '', entry: 'cli', at: now, fiveHour: { pct: five, resetsAt: now + 80 * MIN }, sevenDay: { pct: week, resetsAt: now + 3 * 24 * 60 * MIN } });

describe('Kalan hak karosu', () => {
  it('tek hesap: 5 saatlik hak büyük, hafta altta', () => {
    const card = limitCard([account(1, '', 62, 29)], now)!;
    expect(card).toMatchObject({ title: '%38', sub: '5 saatlik hak', reset: '1 sa 20 dk sonra yenilenir' });
    expect(card.rows.map(r => [r.name, r.value])).toEqual([['5 saat', '%38'], ['Hafta', '%71']]);
    expect(card.rest.map(r => r.name)).toEqual(['Hafta']);
  });

  it('iki hesap: hakkı en az kalan önde, satırlarda adı yazar', () => {
    const card = limitCard([account(1, 'İş', 62, 29), account(2, 'Kişisel', 91, 80)], now)!;
    expect(card).toMatchObject({ title: '%9', sub: 'Kişisel, 5 saat' });
    expect(card.rest.map(r => r.name)).toEqual(['Kişisel, hafta', 'İş, 5 saat']);
  });

  it('veri yoksa kart boş hâlini gösterir', () => {
    expect([limitCard(null, now), limitCard([], now), limitCard([{ ...account(1, '', 0, 0), fiveHour: null, sevenDay: null }], now)]).toEqual([null, null, null]);
  });
});

describe('Bugünkü iş karosu', () => {
  it('süre, satırlar ve son yedi gün', () => {
    const card = workCard({ activeMs: 192 * MIN, files: 9, added: 1412, removed: 96, days: [0, 10, 20, 40, 0, 0, 20] }, new Date(now));
    expect(card).toMatchObject({ title: '3 sa 12 dk', lines: '1.412 satır eklendi', detail: '9 dosyada 1.412 satır eklendi, 96 silindi' });
    expect(card.days.map(d => d.name)).toEqual(['Cum', 'Cmt', 'Paz', 'Pzt', 'Sal', 'Çar', 'Per']);
    expect([card.days[3]!.part, card.days[6]!.part, card.days[6]!.today, card.days[5]!.today]).toEqual([1, 0.5, true, false]);
  });

  it('hiç iş yokken sıfıra bölünmez', () => {
    const card = workCard({ activeMs: 0, files: 0, added: 0, removed: 0, days: [0, 0, 0, 0, 0, 0, 0] }, new Date(now));
    expect([card.title, card.lines, card.days[0]!.part]).toEqual(['0 dk', 'Değişen satır yok', 0]);
  });

  it('okuma aralığı AI panelininkinden kısa değil (yoksa panelin eski günleri silinirdi)', () => {
    for (let i = 0; i < 7; i++) {
      const s = usageSpans(new Date(2026, 11, 20 + i, 12));
      const panel = Math.min(...[...s.days, s.today, s.week, s.lastWeek].map(x => x.from));
      expect(Math.min(...[...s.days, s.today].map(x => x.from))).toBe(panel);
    }
  });
});

describe('Değişiklikler karosu', () => {
  const repo = (name: string, changes: number, ahead = 0, failed = false) => ({ name, changes, ahead, failed });
  const card = (...repos: Changes['repos']) => changesCard({ git: true, repos });

  it('dosyası çok olan önce, temiz depo yazılmaz', () => {
    const c = card(repo('blog', 0, 1), repo('temiz', 0), repo('api', 2, 3), repo('zodyvel', 5));
    expect([c.title, c.sub]).toEqual(['7 dosya', 'commit bekliyor']);
    expect(c.rows).toEqual([{ name: 'zodyvel', value: '5 dosya' }, { name: 'api', value: '2 dosya, 3 commit' }, { name: 'blog', value: '1 commit gönderilmedi' }]);
  });

  it('temiz, okunamayan ve eksik hâller', () => {
    expect(card(repo('a', 0, 2)).title).toBe('2 commit');
    expect(card(repo('a', 0)).title).toBe('Temiz');
    expect(card(repo('a', 0), repo('b', 0, 0, true))).toMatchObject({ title: 'Okunamadı', sub: '1 depoya bakılamadı' });
    expect([card().title, changesCard({ git: false, repos: [] }).title]).toEqual(['Depo yok', 'Git yok']);
  });
});

describe('Sayaç ve Bilgisayar karoları', () => {
  const meter = (patch: Partial<MeterState>): MeterState => ({ id: 4, name: 'Odak', color: '', sound: true, minutes: 25, endsAt: null, leftMs: 25 * MIN, day: '', rounds: 0, doneMs: 0, ...patch }) as MeterState;

  it('sayaç: yok, duruyor, çalışıyor, bitti', () => {
    expect(timerCard([], now)).toMatchObject({ id: null, title: '25:00', running: false });
    expect(timerCard([meter({})], now)).toMatchObject({ id: 4, title: '25:00', sub: 'Odak, 25 dakika', act: 'Başlat', part: 1 });
    expect(timerCard([meter({ endsAt: now + 5 * MIN })], now)).toMatchObject({ title: '05:00', running: true, act: 'Duraklat', part: 0.2 });
    expect(timerCard([meter({ leftMs: 0 })], now)).toMatchObject({ title: 'Bitti', act: 'Yeniden başlat', part: 0 });
  });

  it('bilgisayar: CPU, ekran kartı, en sonda bellek', () => {
    expect(systemBars(null)).toBeNull();
    const bars = systemBars({ cpu: 18, ramUsedGb: 9.7, ramTotalGb: 16, gpus: [{ name: 'X', util: 95, vramUsedGb: 0, vramTotalGb: 0 }] })!;
    expect(bars.map(b => [b.name, b.value, b.tone])).toEqual([['CPU', '%18', 'ok'], ['Ekran kartı', '%95', 'bad'], ['Bellek', '9,7 / 16,0 GB', 'ok']]);
  });
});

describe('okuma ve ölçüm yalnız menü açıkken', () => {
  const start = readFileSync('src/start/Start.svelte', 'utf8');
  const data = readFileSync('src/start/data.svelte.ts', 'utf8');

  it('kapanış başlar başlamaz ve yeniden açılışta sıfırlanır', () => {
    expect(start).toMatch(/async function closed\(\) \{\s+const mine = \+\+turn;\s+drawn = 0;/);
    expect(start).toMatch(/const mine = \+\+turn;\s+drawn = 0;\s+clearTimeout\(timer\);\s+armed = false;\s+reset\(\);/);
    expect(start).toContain('const measuring = $derived(!!drawn && feeds.system);');
    for (const read of ['readWork', 'readChanges']) expect(start).toContain(`} else if (drawn) return untrack(${read});`);
  });

  it('duran ölçüm Rust’a söylenir, not ve dosya adı konsola yazılmaz', () => {
    expect(data).toMatch(/return \(\) => \{\s+off\(\);\s+void call\('widgets_system', \{ on: false \}\);/);
    expect(data).not.toContain('console.');
    expect(readFileSync('src/start/NotePart.svelte', 'utf8')).not.toContain('console.');
    expect(readFileSync('src-tauri/src/start/cards.rs', 'utf8')).not.toContain('debuglog');
  });
});
