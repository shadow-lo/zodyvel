import { describe, expect, it } from 'vitest';
import { dragGroup } from '../src/dock/group';
import { toSlot } from '../src/dock/preview/slots';

describe('dock önizleme yuvası', () => {
  it('CSS dikdörtgenini fiziksel piksele çevirir, kenarlık kadar içeri alır', () => {
    expect(toSlot(7, { left: 15, top: 43, right: 179, bottom: 143 }, 1)).toEqual({ hwnd: 7, left: 16, top: 44, right: 178, bottom: 142 });
    expect(toSlot(7, { left: 15, top: 43, right: 179, bottom: 143 }, 1.5)).toEqual({ hwnd: 7, left: 24, top: 66, right: 267, bottom: 213 });
  });
  it('boş ya da bozuk ölçek çökertmez', () => {
    const s = toSlot(1, { left: 10, top: 10, right: 10, bottom: 10 }, 0);
    expect(s.right).toBeGreaterThanOrEqual(s.left);
    expect(s.bottom).toBeGreaterThanOrEqual(s.top);
  });
});

describe('dock sürükle grupları', () => {
  const items = [
    { key: 'pin:a', pinId: 'a' },
    { key: 'pin:b', pinId: 'b' },
    { key: 'exe:x', pinId: null },
    { key: 'exe:y', pinId: null },
  ];
  it('sabit sabitlerle', () => {
    const g = dragGroup(items, 'pin:b')!;
    expect(g.group.map(i => i.key)).toEqual(['pin:a', 'pin:b']);
    expect(g.from).toBe(1);
  });
  it('açık uygulama açık uygulamalarla', () => {
    const g = dragGroup(items, 'exe:y')!;
    expect(g.group.map(i => i.key)).toEqual(['exe:x', 'exe:y']);
    expect(g.from).toBe(1);
  });
  it('olmayan düğme', () => {
    expect(dragGroup(items, 'yok')).toBeNull();
  });
});
