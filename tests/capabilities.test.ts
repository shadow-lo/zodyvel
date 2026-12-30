import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
// @ts-expect-error: betik .mjs, tür bildirimi yok
import { build } from '../scripts/capabilities.mjs';

// W6a: pencere başına izin dosyaları arayüzle güncel olmalı (yeni bir `call('x')` eklenince izin de eklenir).
describe('pencere izinleri', () => {
  const files = build() as Record<string, string>;

  it('izin dosyaları güncel (node scripts/capabilities.mjs)', () => {
    for (const [label, text] of Object.entries(files)) {
      expect(readFileSync(`src-tauri/capabilities/${label}.json`, 'utf8'), label).toBe(text);
    }
  });

  it('güncelleme ve çerçeve pencereleri yalnız kendi komutlarını alır', () => {
    const perms = (label: string) => JSON.parse(files[label] ?? '{}').permissions as string[];
    // Dil bilgisi (salt okunur, tek kelime) yazısı olan her pencerenindir.
    expect(perms('update').filter(p => p.startsWith('allow-') && p !== 'allow-lang-get').every(p => p.startsWith('allow-update-'))).toBe(true);
    expect(perms('remote-frame').filter(p => p.startsWith('allow-'))).toEqual(['allow-remote-state']);
    expect(perms('island')).not.toContain('allow-report-debug');
    expect(perms('settings')).not.toContain('allow-remote-start');
    // Önizleme verisi (yalnız `pnpm dev`) widget ve dock pencerelerine ada komutlarını açmasın.
    for (const label of ['widgets', 'widgets-drawer', 'dock']) {
      for (const p of ['allow-update-settings', 'allow-agents-decide', 'allow-agents-answer', 'allow-start-task']) expect(perms(label), label).not.toContain(p);
    }
  });
});
