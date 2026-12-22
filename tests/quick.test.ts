import { describe, expect, it } from 'vitest';
import { asUrl, MAX_ITEMS, quickResults, score, type QuickSources } from '../src/lib/quick';

const src: QuickSources = {
  apps: [
    { id: 'a1', name: 'Notepad++', folder: '' },
    { id: 'a2', name: 'Visual Studio Code', folder: 'Visual Studio Code' },
    { id: 'a3', name: 'Discord', folder: 'Discord Inc' },
    { id: 'a4', name: 'Google Chrome', folder: '' },
    { id: 'a5', name: 'Görev Zamanlayıcı', folder: 'Windows Araçları' },
  ],
  shortcuts: [{ id: 's1', name: 'Notlar' }],
  settings: [
    { id: 'bildirim', name: 'Bildirimler' },
    { id: 'kisayol', name: 'Kısayollar' },
  ],
};

describe('arama çubuğu: puan', () => {
  it('tam > baştan > kelime başı > baş harfler > içinde', () => {
    expect(score('Discord', 'discord')).toBe(100);
    expect(score('Discord', 'dis')).toBe(80);
    expect(score('Google Chrome', 'chr')).toBe(60);
    expect(score('Visual Studio Code', 'vsc')).toBe(50);
    expect(score('Discord', 'cor')).toBe(30);
    expect(score('Discord', 'x')).toBe(0);
    expect(score('Görev Zamanlayıcı', 'gorev')).toBe(80);
  });
});

describe('arama çubuğu: sonuçlar', () => {
  it('hesapta liste yok, sonuç var', () => {
    expect(quickResults('15+3', src)).toEqual({ calc: 18, items: [] });
  });

  it('uygulama, kısayol, ayar; sonda web', () => {
    const r = quickResults('not', src);
    expect(r.calc).toBe(null);
    expect(r.items.map(i => i.kind)).toEqual(['shortcut', 'app', 'web']);
    expect(r.items[0]?.title).toBe('Notlar');
    expect(r.items.at(-1)).toMatchObject({ kind: 'web', id: 'not' });
  });

  it('ayar sayfası bulunur', () => {
    const r = quickResults('kisayol', src);
    expect(r.items[0]).toMatchObject({ kind: 'setting', id: 'kisayol' });
  });

  it('hiçbir şeye uymayan metin yalnız web', () => {
    const r = quickResults('ankara hava durumu', src);
    expect(r.items).toEqual([{ kind: 'web', id: 'ankara hava durumu', title: 'Tarayıcıda ara', hint: '“ankara hava durumu”' }]);
  });

  it('adres önce gelir; satır sayısı sınırlı', () => {
    expect(quickResults('github.com', src).items[0]).toMatchObject({ kind: 'url', id: 'https://github.com' });
    const many: QuickSources = { ...src, apps: Array.from({ length: 30 }, (_, i) => ({ id: `x${i}`, name: `App ${i}`, folder: '' })) };
    expect(quickResults('app', many).items.length).toBe(MAX_ITEMS);
  });

  it('boş sorgu boş', () => {
    expect(quickResults('   ', src)).toEqual({ calc: null, items: [] });
  });
});

describe('arama çubuğu: adres', () => {
  it('adresleri tanır, sayı ve dosya adlarını tanımaz', () => {
    expect(asUrl('github.com')).toBe('https://github.com');
    expect(asUrl('docs.rs/tauri')).toBe('https://docs.rs/tauri');
    expect(asUrl('https://example.com/a?b=1')).toBe('https://example.com/a?b=1');
    expect(asUrl('localhost:1420')).toBe('http://localhost:1420');
    for (const t of ['1.5', 'not.txt', 'setup.exe', 'hava durumu', 'ankara', 'javascript:alert(1)', 'file:///c:/x']) {
      expect(asUrl(t), t).toBe(null);
    }
  });
});
