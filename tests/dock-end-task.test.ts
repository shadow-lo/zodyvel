import { readFileSync } from 'node:fs';
import { render } from 'svelte/server';
import { describe, expect, it } from 'vitest';
import { demoMenu } from '../src/dock/demo';
import Menu from '../src/dock/flyout/Menu.svelte';
import { rowOf } from '../src/settings/rows';

const read = (path: string) => readFileSync(new URL(`../${path}`, import.meta.url), 'utf8');

describe('Dock: Görevi sonlandır', () => {
  it('ayar kapalı gelir, kaydedilmemiş işin kaybolacağını söyler', () => {
    const page = read('src/settings/pages/Dock.svelte');
    expect(page).toContain('endTask: false');
    expect(page).toContain('dock.prefs.endTask ?? false');
    // Uyarı "?" metninde değil, satırın hep görünen yazısında; sayfa onu başka yazıyla değiştirmez.
    const row = rowOf('dock.sag-tikta-gorevi-sonlandir');
    expect(row.title).toContain('Görevi sonlandır');
    expect(row.text).toContain('Kaydedilmemiş iş kaybolur');
    const tag = /<Row id="dock\.sag-tikta-gorevi-sonlandir"[^\n]*/.exec(page)![0];
    expect(tag).toContain('endTask');
    expect(tag).not.toMatch(/\s(text|title)=/);
  });

  it('satır kimliği Rust ile aynı, sonuç gelene kadar ikinci basış iş yapmaz', () => {
    const menu = read('src/dock/flyout/Menu.svelte');
    const row = /pub const ROW: &str = "(\w+)"/.exec(read('src-tauri/src/dock/endtask.rs'))![1];
    expect(menu).toContain(`const END = '${row}|';`);
    expect(menu).toMatch(/async function endTask\(key: string\) \{\s*if \(ending\) return;/);
  });

  it('menü sunucuda da çizilir (içerik sonradan gelir)', () => {
    expect(render(Menu, { props: { close: async () => {}, demo: demoMenu } }).body).toBeTypeOf('string');
    expect(demoMenu.sections.at(-1)!.rows).toEqual([{ id: 'end|a', icon: 'end', label: 'Görevi sonlandır', danger: true }]);
  });
});
