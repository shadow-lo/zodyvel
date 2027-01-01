// Arama dizini: sayfalar (pages.ts) ve satırlar (rows.ts). İlk aramada bir kez kurulur.

import { buildIndex, type Entry, type Source } from '../lib/search';
import { PIXEL_TONES } from '../lib/pixel';
import { LAYOUTS, THEMES } from '../lib/theme';
import { PAGES, pathOf, type Page } from './pages';
import { ROWS, rowOf, type RowDef } from './rows';

const whereOf = (page: Page, more = false): string => (more ? `${pathOf(page)} › Diğer ayarlar` : pathOf(page));

function rowSource(r: RowDef): Source {
  return { kind: 'row', id: r.id, page: r.page, title: r.title, hint: r.text, where: whereOf(r.page, r.more), also: [...(r.was ?? []), r.words ?? ''] };
}

/** Bir satırın seçenekleri de adıyla aranır ("Okyanus", "Kokpit"): aynı satıra gider. */
function options(id: string, list: readonly { name: string; note?: string }[]): Source[] {
  const r = rowOf(id);
  return list.map(o => ({ kind: 'row', id, page: r.page, title: o.name, hint: o.note, where: `${pathOf(r.page)} › ${r.title}` }));
}

export function build(logo: boolean): Entry[] {
  return buildIndex([
    ...PAGES.map((p): Source => ({ kind: 'page', id: p.id, page: p.id, title: p.name, hint: p.lead, where: 'Sayfa' })),
    ...ROWS.filter(r => logo || !r.logo).map(rowSource),
    ...options('gorunum.tema', LAYOUTS),
    ...options('gorunum.renk', THEMES),
    ...options('gorunum.piksel-rengi', PIXEL_TONES),
  ]);
}

let cached: Entry[] | null = null;
export const index = (): Entry[] => (cached ??= build(__LOGO__));
