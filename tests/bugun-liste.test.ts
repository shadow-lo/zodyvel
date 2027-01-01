// Bugün sayfası: Yapılacaklar'ın ayrı sekmesi kapalıyken de liste ve yeni iş satırı durur, Ajanda'ya yönlendiren yazı yoktur.
import { render } from 'svelte/server';
import { beforeEach, describe, expect, it } from 'vitest';
import DetailToday from '../src/island/views/DetailToday.svelte';
import SadeToday from '../src/island/views/sade/SadeToday.svelte';
import { data, type IslandContext } from '../src/lib/store.svelte';
import { defaultSettings } from '../src/lib/types';

const ctx = {
  today: { todos: [{ id: 1, text: 'Süt al', done: false, tag: '' }], events: [], meters: [], modes: [], mode: null },
  agents: [],
  approvals: [],
} as unknown as IslandContext;

function pages(modules: { today: boolean; todos: boolean; agenda: boolean }): string[] {
  Object.assign(data.settings.modules, modules);
  return [render(DetailToday, { props: { ctx } }).body, render(SadeToday, { props: { ctx, s: { addTodo: false } as never } }).body];
}

describe('Bugün sayfasındaki iş listesi', () => {
  beforeEach(() => void (data.settings = structuredClone(defaultSettings)));

  for (const agenda of [true, false])
    for (const todos of [true, false])
      it(`Yapılacaklar sekmesi ${todos ? 'açık' : 'kapalı'}, Ajanda ${agenda ? 'açık' : 'kapalı'}`, () => {
        for (const html of pages({ today: true, todos, agenda })) {
          expect(html).toContain('Süt al');
          expect(html).toContain('<input');
          expect(html).not.toMatch(/Ajanda/);
        }
      });
});
