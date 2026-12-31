import { parse } from 'svelte/compiler';
import { describe, expect, it } from 'vitest';

// Ada penceresi odak almaz (tıklayınca arkadaki uygulamanın klavyesi kesilmesin). Bu yüzden adadaki her yazı kutusu
// klavyeyi kendisi ister (`startTyping`). İstemeyen kutu tıklanır, imleci yanıp söner ama tuşlar arkadaki uygulamaya
// gider: 0.13.4'te ilk kurulumdaki ad kutusu böyleydi.
const files = import.meta.glob<string>('../src/island/**/*.svelte', { query: '?raw', import: 'default', eager: true });

interface Node {
  type?: string;
  name?: string;
  start?: number;
  attributes?: Node[];
  value?: unknown;
}
const NOT_TEXT = ['checkbox', 'radio', 'range', 'file', 'color', 'button', 'submit', 'hidden'];

/** Dosyadaki yazı kutuları: açılış etiketinin kaynağı (özellikler). */
function boxes(code: string): string[] {
  const found: string[] = [];
  const text = (a: Node) => code.slice(a.start, (a as { end?: number }).end);
  const visit = (node: unknown): void => {
    if (Array.isArray(node)) return node.forEach(visit);
    if (!node || typeof node !== 'object') return;
    const el = node as Node;
    if (el.type === 'RegularElement' && (el.name === 'input' || el.name === 'textarea')) {
      const attributes = (el.attributes ?? []).map(text);
      if (!NOT_TEXT.some(kind => attributes.includes(`type="${kind}"`))) found.push(attributes.join(' '));
    }
    Object.values(node).forEach(visit);
  };
  visit(parse(code, { modern: true }).fragment);
  return found;
}
const all = Object.entries(files).flatMap(([path, code]) => boxes(code).map(tag => ({ file: path.replace('../src/island/', ''), tag })));

describe('adadaki yazı kutuları', () => {
  it('kutular bulunur (test boşa dönmesin)', () => {
    expect(all.length).toBeGreaterThan(20);
    expect(all.map(b => b.file)).toEqual(expect.arrayContaining(['parts/SetupList.svelte', 'parts/NoticeWrite.svelte', 'views/ClockHome.svelte']));
  });

  it('her kutu odaklanınca klavyeyi ister', () => {
    expect(all.filter(b => !/onfocus=\{[^]*startTyping/.test(b.tag)).map(b => `${b.file}: ${b.tag}`)).toEqual([]);
  });

  it('kapalı adada yazılan ekranlar klavyeyi kendileri geri verir (Rust yalnız açık ada kapanınca verir)', () => {
    for (const file of ['SetupList', 'NoticeWrite']) expect(files[`../src/island/parts/${file}.svelte`], file).toMatch(/return stopTyping;|=> stopTyping\(\)/);
  });
});
