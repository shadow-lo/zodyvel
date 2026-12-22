import { describe, expect, it } from 'vitest';
import { addUrl, normalizeUrl, siteNote, statusText } from '../src/lib/sites';

describe('site izleme (F3)', () => {
  it('adres: şema eklenir, geçersizler reddedilir', () => {
    expect(normalizeUrl('ornek.com')).toBe('https://ornek.com');
    expect(normalizeUrl(' http://ornek.com/a ')).toBe('http://ornek.com/a');
    expect(normalizeUrl('localhost:8080')).toBe('https://localhost:8080');
    expect(normalizeUrl('javascript:alert(1)')).toBeNull();
    expect(normalizeUrl('ftp://x.com')).toBeNull();
    expect(normalizeUrl('https://a b.com')).toBeNull();
    expect(normalizeUrl('https://')).toBeNull();
    expect(normalizeUrl('')).toBeNull();
  });

  it('en çok 5, tekrar yok', () => {
    const five = ['a', 'b', 'c', 'd', 'e'].map(h => `https://${h}.com`);
    expect(addUrl(five, 'f.com')).toEqual({ error: 'En çok 5 adres izlenir.' });
    expect(addUrl(['https://a.com'], 'HTTPS://A.com')).toEqual({ error: 'Bu adres zaten listede.' });
    expect(addUrl([], 'a.com')).toEqual({ urls: ['https://a.com'] });
  });

  it('durum yazısı ve düştü notu', () => {
    expect(statusText(undefined)).toBe('henüz bakılmadı');
    expect(statusText({ url: 'u', up: true, code: 200, ms: 142, checkedAt: 1 })).toBe('son: 200 · 142 ms');
    expect(statusText({ url: 'u', up: false, code: null, ms: 10000, checkedAt: 1 })).toBe('son: yanıt yok');
    expect(siteNote({ url: 'https://ornek.com', host: 'ornek.com', reason: '3 denemede zaman aşımı', at: 5 })).toEqual({
      key: 'site:https://ornek.com:5',
      mood: 'error',
      title: 'ornek.com yanıt vermiyor',
      detail: 'Site · 3 denemede zaman aşımı',
      tab: 'pc',
    });
  });
});
