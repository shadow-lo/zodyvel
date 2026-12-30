import ring from '../src-tauri/ring-core/ornek.json';
import { expect, it } from 'vitest';
import { iconName, pixelIcon } from '../src/ring/icons';

it('bilinmeyen simge dosya simgesine düşer', () => {
  expect(iconName('yok')).toBe('file');
  expect(iconName('toString')).toBe('file');
  expect(pixelIcon('yok')).toBe(pixelIcon('file'));
});

it("örnek ring.json'daki simgelerin hepsi var", () => {
  type Row = { icon: string; items?: Row[] };
  const sample = ring as { items: Row[] };
  const names = sample.items.flatMap((i) => [i.icon, ...(i.items ?? []).map((k) => k.icon)]);
  expect(names.filter((n) => iconName(n) !== n)).toEqual([]);
});
