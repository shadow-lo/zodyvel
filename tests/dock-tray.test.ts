import { describe, expect, it } from 'vitest';
import { badgePollMs, badgeText, splitTray, trayPopSize, type TrayItem } from '../src/dock/tray';

const item = (id: string, promoted: boolean): TrayItem => ({ id, label: id, promoted, icon: null });

describe('dock tepsisi', () => {
  it('görünür ve taşma ayrımı sırayı korur', () => {
    const { shown, hidden } = splitTray([item('a', true), item('b', false), item('c', true), item('d', false)]);
    expect(shown.map(i => i.id)).toEqual(['a', 'c']);
    expect(hidden.map(i => i.id)).toEqual(['b', 'd']);
    expect(splitTray([])).toEqual({ shown: [], hidden: [] });
  });

  it('taşma menüsü ölçüsü satır sayısına göre', () => {
    // 3 sütun: 9 + 90 + 4 + 9 = 112 (Rust FLYOUT_TRAY ile aynı genişlik).
    expect(trayPopSize(1)).toEqual({ width: 112, height: 48 });
    expect(trayPopSize(3).height).toBe(48);
    expect(trayPopSize(4).height).toBe(80);
    expect(trayPopSize(7).height).toBe(112);
    expect(trayPopSize(0).height).toBe(48);
  });
});

describe('dock rozetleri', () => {
  it('sayı yazısı', () => {
    expect(badgeText(undefined)).toBeNull();
    expect(badgeText(0)).toBeNull();
    expect(badgeText(-2)).toBeNull();
    expect(badgeText(1)).toBe('1');
    expect(badgeText(9)).toBe('9');
    expect(badgeText(10)).toBe('9+');
    expect(badgeText(250)).toBe('9+');
  });

  it('abonelik varsa seyrek yoklama', () => {
    expect(badgePollMs(true)).toBeGreaterThan(badgePollMs(false));
  });
});
