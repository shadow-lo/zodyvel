import { describe, expect, it } from 'vitest';
import { calculate, copyText, formatResult } from '../src/lib/calc';

describe('hesap: temel işlemler', () => {
  it('dört işlem, öncelik, parantez', () => {
    expect(calculate('15+3')).toBe(18);
    expect(calculate('2+3*4')).toBe(14);
    expect(calculate('(2+3)*4')).toBe(20);
    expect(calculate('10/4')).toBe(2.5);
    expect(calculate('7 × 6')).toBe(42);
    expect(calculate('9 ÷ 3')).toBe(3);
    expect(calculate('3x4')).toBe(12);
    expect(calculate('2^3^2')).toBe(512);
    expect(calculate('-5+2')).toBe(-3);
    expect(calculate('√16+1')).toBe(5);
    expect(calculate('15+3=')).toBe(18);
  });

  it('ondalık: virgül Türkçe, yoksa nokta', () => {
    expect(calculate('3,5*2')).toBe(7);
    expect(calculate('1.250,5+0,5')).toBe(1251);
    expect(calculate('15.5+0.5')).toBe(16);
  });

  it('tek yüzde', () => {
    expect(calculate('%50')).toBe(0.5);
    expect(calculate('50%')).toBe(0.5);
  });
});

describe('hesap: yüzde', () => {
  it('hesap makinesi kuralı', () => {
    expect(calculate('200+10%')).toBe(220);
    expect(calculate('200 + %10')).toBe(220);
    expect(calculate('200-25%')).toBe(150);
    expect(calculate('200*15%')).toBe(30);
    expect(calculate('50%*4')).toBe(2);
  });
});

describe('hesap sayılmayanlar', () => {
  it('tek sayı, metin, hatalı ifade, sıfıra bölme', () => {
    for (const text of ['', '2026', '(5)', 'notepad', 'chrome', 'ankara hava durumu', '1+', '2**3', '(1+2', '1/0', '√-4', 'alert(1)', '1e5+1', 'xbox']) {
      expect(calculate(text), text).toBe(null);
    }
    expect(calculate('1+'.repeat(150) + '1')).toBe(null);
    expect(calculate('('.repeat(40) + '1+1' + ')'.repeat(40))).toBe(null);
  });
});

describe('hesap: diğer diller', () => {
  it('İngilizcede nokta ondalık, virgül binlik', () => {
    expect(calculate('1,234.5+1', 'en-GB')).toBe(1235.5);
    expect(calculate('1,000*2', 'en-GB')).toBe(2000);
    expect(calculate('3,5*2', 'en-GB')).toBe(7);
    expect(calculate('1,2,3+1', 'en-GB')).toBe(null);
    expect(formatResult(1234.5, 'en-GB')).toBe('1,234.5');
    expect(copyText(1234.5, 'en-GB')).toBe('1234.5');
    expect(formatResult(1.5e20, 'en-GB')).toBe('1.500000e+20');
  });
  it('boşluklu binlik ve tam genişlikte rakam', () => {
    for (const tag of ['fr-FR', 'pl-PL', 'ru-RU']) {
      expect(calculate('12 345,5+1', tag), tag).toBe(12346.5);
      expect(copyText(12345.5, tag), tag).toBe('12345,5');
      expect(calculate(`${formatResult(1234567.5, tag)}*2`, tag), tag).toBe(2469135);
    }
    expect(calculate('１２＋３', 'ja-JP')).toBe(15);
    expect(calculate('1 234+1')).toBe(null);
  });
});

describe('hesap: biçim', () => {
  it('Türkçe gösterim ve pano metni', () => {
    expect(formatResult(18)).toBe('18');
    expect(formatResult(1234.5)).toBe('1.234,5');
    expect(copyText(1234.5)).toBe('1234,5');
    expect(formatResult(0.1 + 0.2)).toBe('0,3');
  });
});
