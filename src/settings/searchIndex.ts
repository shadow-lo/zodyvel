// Arama dizini: sayfaların kaynağı derleme sırasında metin olarak alınır (`?raw`), satırlar lib/search.ts'de
// ayıklanır. Çalışma anında sayfalar çizilmez; dizin ilk aramada bir kez kurulur.

import { buildIndex, fold, withoutLogo, type Entry } from '../lib/search';
import { lang, t } from '../lib/i18n';
import { MODULE_GROUPS, MODULES } from '../lib/modules';
import { PIXEL_TONES } from '../lib/pixel';
import { LAYOUTS, THEMES } from '../lib/theme';
import { FEATURE_GROUP_PAGE, GROUPS, PAGES, SOURCES, topOf } from './pages';
import type { Page } from './state.svelte';

const raw = import.meta.glob('./pages/*.svelte', { query: '?raw', import: 'default', eager: true }) as Record<string, string>;
/** Sayfaya gömülü bölümler: satırları o sayfanın aramasına eklenir (şimdilik yok). */
const EMBEDDED: Partial<Record<string, string>> = {};

const drawn = (source: string): string => (__LOGO__ ? source : withoutLogo(source));

/** Kaynak Türkçedir: satır yazıları, eklentinin kurduğu anahtarla ("{0}" yer tutuculu) seçili dile çevrilir. */
function translated(source: string): string {
  if (lang === 'tr') return source;
  return source.replace(/(<(b|h3|small)\b[^>]*>)([^<]*)(?=<\/\2\s*>)/g, (all, open: string, _tag, text: string) => {
    let n = 0;
    const key = text.replace(/\{(?:[^{}]|\{[^{}]*\})*\}/g, () => `{${n++}}`).replace(/\s+/g, ' ').trim();
    const out = t(key);
    return out === key ? all : open + out;
  });
}

let cached: Entry[] | null = null;

export function index(): Entry[] {
  if (!cached) {
    const sources = Object.fromEntries(PAGES.map(p => [p.id, translated(drawn(raw[`./pages/${SOURCES[p.id]}.svelte`] ?? '') + (EMBEDDED[p.id] ?? ''))]));
    // Tema adları ve modüller kodla üretildiği için kaynaktan okunamaz; elle eklenir.
    const themes = [
      ...LAYOUTS.map(l => ({ page: 'gorunum', group: 'Tema', title: l.name, hint: l.note })),
      ...THEMES.map(t => ({ page: 'gorunum', group: 'Renk tonu', title: t.name, hint: t.note })),
      ...PIXEL_TONES.map(t => ({ page: 'gorunum', group: 'Piksel rengi', title: t.name, hint: t.note })),
      // T1: Modüller sayfasının satırları da listeden çizilir.
      ...MODULES.map(m => ({ page: 'moduller', group: MODULE_GROUPS.find(g => g.id === m.group)!.title, title: m.title, hint: m.text })),
    ];
    cached = place(buildIndex(PAGES, sources, themes));
  }
  return cached;
}

/** Denetim Merkezi: Özellikler satırları konularının üst sayfasına gider; satırın "nerede" yazısı üst sayfanın
 *  adıdır. Menüdeki üst sayfa adları ("Sistem", "Zody ve AI") da aranır. */
function place(entries: Entry[]): Entry[] {
  const out = entries.map(e => {
    const page = e.kind === 'row' && e.page === 'ozellikler' ? (FEATURE_GROUP_PAGE[e.group] ?? e.page) : (e.page as Page);
    if (e.kind === 'page') return e;
    const pageName = GROUPS.find(g => g.id === topOf(page))!.title;
    return { ...e, page, pageName, fWhere: fold(`${pageName} ${e.group}`) };
  });
  const names = new Set(PAGES.map(p => fold(p.name)));
  for (const g of GROUPS) {
    if (names.has(fold(g.title))) continue;
    out.push({ kind: 'page', page: g.pages[0]!, pageName: g.title, group: '', title: g.title, hint: '', fTitle: fold(g.title), fHint: '', fWhere: fold(g.title) });
  }
  return out;
}
