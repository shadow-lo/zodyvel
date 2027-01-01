import { describe, expect, it } from 'vitest';
import { fold, search } from '../src/lib/search';
import { LAYOUTS, THEMES } from '../src/lib/theme';
import { PAGES } from '../src/settings/pages';
import { ROWS } from '../src/settings/rows';
import { build } from '../src/settings/searchIndex';

const index = build(true);

describe('arama: Türkçe katlama', () => {
  it('büyük/küçük harf, ı/i ve aksanlar', () => {
    expect(fold('İĞNE ŞEKER ÇÖP ÜZÜM IŞIK')).toBe('igne seker cop uzum isik');
    expect(fold('  ışık  Ada ')).toBe('isik ada');
    expect(fold('Gün batımı')).toBe('gun batimi');
  });

  it('klavyede aksansız ve kesme işaretsiz yazılan sorgu bulur', () => {
    expect(search(index, 'gorunum')[0]?.title).toBe('Görünüm');
    expect(search(index, 'ISIK').length).toBe(search(index, 'ışık').length);
    expect(search(index, 'gun batimi')[0]?.title).toBe('Gün batımı');
    expect(search(index, 'zodynin isleri')[0]?.id).toBe('isler');
  });
});

describe('arama dizini', () => {
  it('her sayfa, her satır ve tema adları dizinde', () => {
    for (const p of PAGES) expect(index.some(e => e.kind === 'page' && e.id === p.id), p.id).toBe(true);
    for (const r of ROWS) expect(index.some(e => e.kind === 'row' && e.id === r.id && e.title === r.title), r.id).toBe(true);
    for (const l of [...LAYOUTS, ...THEMES]) expect(index.some(e => e.title === l.name && e.page === 'gorunum'), l.name).toBe(true);
  });

  it('logosuz derlemede çizilmeyen satır aranmaz, ötekiler kalır', () => {
    const plain = build(false).map(e => e.id);
    expect(ROWS.some(r => r.logo)).toBe(true);
    for (const r of ROWS) expect(plain.includes(r.id), r.id).toBe(!r.logo);
  });

  it('sonuç nerede olduğunu yazar', () => {
    const where = (id: string) => index.find(e => e.id === id)?.where;
    expect(where('limit.claude-limit-kartlari')).toBe('Yapay zekâ › Limit ve kullanım');
    expect(where('ada.boyut')).toBe('Ada');
    expect(where('ada.acilma-gecikmesi')).toBe('Ada › Diğer ayarlar');
  });
});

describe('arama sıralaması', () => {
  it('ad eşleşmesi önce gelir; sayfa satırdan önce', () => {
    const hits = search(index, 'ada');
    expect(hits[0]).toMatchObject({ kind: 'page', title: 'Ada' });
  });

  it('eski ad ve eş anlamlı da bulur', () => {
    expect(search(index, 'minimal mod')[0]?.id).toBe('ada.yalniz-zody');
    expect(search(index, 'ai kullanmıyorum')[0]?.id).toBe('ai.yapay-zeka-kullan');
  });

  it('boş sorgu sonuç vermez; çok sözcük hepsini ister', () => {
    expect(search(index, '  ')).toEqual([]);
    expect(search(index, 'dosya rafi').some(e => e.page === 'pc')).toBe(true);
    expect(search(index, 'dosya zzzzqq')).toEqual([]);
  });

  it('en çok 8 sonuç', () => {
    expect(search(index, 'a').length).toBeLessThanOrEqual(8);
  });

  it('renk tonu ve tema adı kendi satırına götürür', () => {
    expect(search(index, 'okyanus')[0]?.id).toBe('gorunum.renk');
    expect(search(index, 'kokpit')[0]?.id).toBe('gorunum.tema');
  });
});
