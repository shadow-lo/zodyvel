// Vite eklentisi: sözlükte (src/lib/i18n/*.json) olan Türkçe metinleri derlemede çeviri çağrısına çevirir.
// Sayfalar Türkçe yazılmaya devam eder; yeni metin için yalnız sözlüğe satır eklenir (node scripts/dil/dil.mjs).

import { readdirSync, readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { rewrite } from './ayikla.mjs';

const DIR = fileURLToPath(new URL('../../src/lib/i18n/', import.meta.url));
const ROOT = fileURLToPath(new URL('../../src/', import.meta.url)).replaceAll('\\', '/');

export const dictionaries = () => readdirSync(DIR).filter(f => f.endsWith('.json')).map(f => DIR + f);

function load() {
  return new Set(dictionaries().flatMap(f => Object.keys(JSON.parse(readFileSync(f, 'utf8')))));
}

export function dil() {
  let keys = load();
  return {
    name: 'zodyvel-dil',
    enforce: 'pre',
    buildStart() {
      keys = load();
      for (const f of dictionaries()) this.addWatchFile(f);
    },
    transform(code, id) {
      const file = id.replaceAll('\\', '/');
      // `?raw` gibi sorgulu istekler kaynağın kendisini ister (ayar araması).
      if (!file.startsWith(ROOT) || file.startsWith(`${ROOT}lib/i18n/`) || !/\.(svelte|ts)$/.test(file)) return null;
      return rewrite(code, file, keys);
    },
  };
}
