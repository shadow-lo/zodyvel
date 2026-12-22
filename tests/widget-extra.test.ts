import { describe, expect, it } from 'vitest';
import { conditionOf, githubWidget, lookedLabel, repoShort, weatherWidget, type NobetData, type WeatherData } from '../src/widgets/extra';

const base: NobetData = { on: true, looked: true, daysAgo: 0, ciRed: [], ciRedCount: 0, reviews: 0, newForks: 0, pushedForks: 0, newIssues: 0, newPulls: 0, local: 0 };

describe('githubWidget', () => {
  it('veri yokken okunuyor der', () => {
    expect(githubWidget(null).note).toBe('Okunuyor…');
  });
  it('nöbet kapalıysa açıklar ve satır göstermez', () => {
    const w = githubWidget({ ...base, on: false });
    expect(w.rows).toEqual([]);
    expect(w.badge).toBe('Kapalı');
    expect(w.note).toContain('nöbeti kapalı');
  });
  it('sakin günde satır yok, rozet Sakin', () => {
    const w = githubWidget(base);
    expect(w.rows).toEqual([]);
    expect(w.badge).toBe('Sakin');
    expect(w.note).toBe('Bugün bakıldı');
  });
  it('kırık CI en kötü ton olur ve depo adı kısalır', () => {
    const w = githubWidget({ ...base, ciRed: ['shadow-lo/zodyvel'], ciRedCount: 1, reviews: 2 });
    expect(w.tone).toBe('bad');
    expect(w.rows[0]).toMatchObject({ key: 'ci', text: 'CI kırık', sub: 'zodyvel' });
    expect(w.rows[1]!.text).toBe('2 inceleme bekliyor');
    expect(w.badge).toBe('Dikkat');
  });
  it('bakılmamışsa rozet Bekliyor ve ton sönük', () => {
    const w = githubWidget({ ...base, looked: false });
    expect(w.badge).toBe('Bekliyor');
    expect(w.tone).toBe('idle');
  });
  it('fork ve issue satırları sayıları yazar', () => {
    const w = githubWidget({ ...base, newForks: 2, pushedForks: 1, newIssues: 1, newPulls: 3 });
    expect(w.rows.map(r => r.text)).toEqual(['3 fork · 2 yeni, 1 güncellendi', 'Yeni: 1 issue, 3 PR']);
  });
});

describe('küçük yardımcılar', () => {
  it('repoShort / lookedLabel', () => {
    expect(repoShort('a/b')).toBe('b');
    expect(repoShort('solo')).toBe('solo');
    expect(lookedLabel(1)).toBe('Dün bakıldı');
    expect(lookedLabel(4)).toBe('4 gün önce bakıldı');
  });
});

const wx: WeatherData = {
  city: 'Ankara', temp: 7.6, feels: 5.2, code: 61, isDay: true, wind: 13.7, min: 3.1, max: 9.4, rain: 40,
  days: [
    { min: 3, max: 9, code: 61, weekday: 5 },
    { min: 2, max: 10, code: 0, weekday: 6 },
    { min: 1, max: 8, code: 71, weekday: 0 },
  ],
  at: 0, stale: false,
};

describe('weatherWidget', () => {
  it('veri yoksa null', () => expect(weatherWidget(null)).toBeNull());
  it('değerleri yuvarlar ve Türkçe yazar', () => {
    const v = weatherWidget(wx)!;
    expect(v.temp).toBe('8°');
    expect(v.label).toBe('Yağmurlu');
    expect(v.detail).toBe('Hissedilen 5° · Rüzgâr 14 km/s');
    expect(v.range).toBe('En az 3° · en çok 9° · Yağış %40');
    expect(v.days.map(d => d.day)).toEqual(['Bugün', 'Cmt', 'Paz']);
    expect(v.note).toBe('');
  });
  it('yağış yoksa o parça yazılmaz, eski veri notu çıkar', () => {
    const v = weatherWidget({ ...wx, rain: null, stale: true })!;
    expect(v.range).toBe('En az 3° · en çok 9°');
    expect(v.note).toContain('Çevrimdışı');
  });
  it('saatler: şimdi ve üçer saat arayla dört değer; veri kısaysa hiç', () => {
    const hourly = Array.from({ length: 13 }, (_, i) => ({ time: `2026-12-22T${String(9 + i).padStart(2, '0')}:00`, temp: i, code: 0 }));
    const v = weatherWidget({ ...wx, hourly })!;
    expect(v.hours.map(h => h.label)).toEqual(['Şimdi', '12', '15', '18', '21']);
    expect(v.hours.map(h => h.temp).slice(1)).toEqual(['3°', '6°', '9°', '12°']);
    expect(weatherWidget({ ...wx, hourly: hourly.slice(0, 12) })!.hours).toEqual([]);
    expect(weatherWidget(wx)!.hours).toEqual([]);
  });
  it('hava kodları', () => {
    expect(conditionOf(0, false).icon).toBe('🌙');
    expect(conditionOf(95).label).toBe('Gök gürültülü');
    expect(conditionOf(999).label).toBe('Bilinmiyor');
  });
});
