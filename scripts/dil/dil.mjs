// Çeviri aracı. Sözlük: src/lib/i18n/<dil>.json, anahtar Türkçe metin.
//   node scripts/dil/dil.mjs                     durum: dil dil, alan alan eksik sayısı
//   node scripts/dil/dil.mjs liste <dil> [yol] [en]  eksikleri numaralı yazar (en: İngilizcesi yanında) → .ceviri/<dil>.json
//   node scripts/dil/dil.mjs al <dil> <dosya>    "numara<TAB>çeviri" satırlarını sözlüğe katar ("-" = metin değil)
//   node scripts/dil/dil.mjs denetle             yer tutucu, fazla satır ve çoğul hataları
//   node scripts/dil/dil.mjs supheli             nesne anahtarı olarak yazılmış Türkçe metinler (çevrilmez, elle bakılır)
import { existsSync, mkdirSync, readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { DEMO, GRAMMAR, own, scan } from './ayikla.mjs';

const ROOT = fileURLToPath(new URL('../../', import.meta.url)).replaceAll('\\', '/');
const DIR = `${ROOT}src/lib/i18n/`;
const WORK = `${ROOT}.ceviri/`;
const NOT = `${ROOT}scripts/dil/degil.json`;
const json = f => (existsSync(f) ? JSON.parse(readFileSync(f, 'utf8')) : null);
const save = (f, v) => writeFileSync(f, `${JSON.stringify(v, null, 1)}\n`);

export const languages = () => readdirSync(DIR).filter(f => f.endsWith('.json')).map(f => f.slice(0, -5));
export const dict = lang => json(`${DIR}${lang}.json`) ?? {};
/** Harf içeren ama arayüz yazısı olmayan sabitler (CSS, tuş adı, seçici). */
export const notText = () => new Set(json(NOT));

export function sources() {
  return readdirSync(`${ROOT}src`, { recursive: true })
    .map(f => `src/${String(f).replaceAll('\\', '/')}`)
    .filter(f => /\.(svelte|ts)$/.test(f) && !f.startsWith('src/lib/i18n/') && ![...DEMO, ...GRAMMAR].some(r => r.test(f)))
    .sort();
}
export const read = f => scan(readFileSync(ROOT + f, 'utf8'), f);

/** Anahtar → ilk geçtiği dosya. İngilizcede dosyaya özel karşılığı olan metin ("Kapat@@Power") öteki dillere de ayrı sorulur. */
export function texts(path = 'src') {
  const skip = notText();
  const en = dict('en');
  const out = new Map();
  for (const f of sources().filter(f => f.startsWith(path)))
    for (const { key } of read(f).items) {
      if (own(key, f) in en) out.set(own(key, f), f);
      else if (!skip.has(key) && !out.has(key)) out.set(key, f);
    }
  return out;
}

const holes = s => [...new Set(s.match(/\{\d\}/g) ?? [])].sort().join();
export function problems(lang, live = texts()) {
  const out = [];
  for (const [key, text] of Object.entries(dict(lang))) {
    const bare = key.split('@@')[0];
    if (!live.has(key)) out.push(`${lang}: kaynakta yok: ${key}`);
    for (const form of holes(bare) ? text.split('|') : [text]) if (holes(form) !== holes(bare)) out.push(`${lang}: yer tutucu farklı: ${key} → ${text}`);
  }
  return out;
}

function main([cmd, lang, a, b]) {
  if (cmd === 'supheli') {
    for (const f of sources()) for (const s of read(f).suspects) console.log(`${f}: ${s.text}`);
  } else if (cmd === 'denetle') {
    const live = texts();
    const all = languages().flatMap(l => problems(l, live));
    console.log(all.join('\n') || 'temiz');
    process.exitCode = all.length ? 1 : 0;
  } else if (cmd === 'liste') {
    const d = dict(lang);
    const en = b === 'en' || a === 'en' ? dict('en') : null;
    const todo = [...texts(a && a !== 'en' ? a : 'src')].filter(([k]) => !(k in d));
    mkdirSync(WORK, { recursive: true });
    save(`${WORK}${lang}.json`, todo.map(([k]) => k));
    let last = '';
    todo.forEach(([k, f], n) => {
      if (f !== last) console.log(`# ${(last = f).slice(4)}`);
      console.log(`${n} ${k.replaceAll('\n', '⏎')}${en?.[k] ? ` ⇒ ${en[k].replaceAll('\n', '⏎')}` : ''}`);
    });
  } else if (cmd === 'al') {
    const keys = json(`${WORK}${lang}.json`);
    const d = dict(lang);
    const not = notText();
    for (const line of readFileSync(a, 'utf8').split(/\r?\n/).filter(Boolean)) {
      const m = /^(\d+)\t(.*)$/.exec(line);
      const key = m && keys[Number(m[1])];
      if (key === undefined || key === null) throw new Error(`anlaşılmayan satır: ${line}`);
      // Metnin başındaki ve sonundaki boşluk ekrandaki boşluktur; çeviride unutulursa anahtardan alınır.
      const text = m[2].replaceAll('⏎', '\n').trim();
      if (text === '-') not.add(key);
      else d[key] = /^\s*/.exec(key)[0] + text + /\s*$/.exec(key)[0];
    }
    const sorted = Object.fromEntries(Object.entries(d).sort(([x], [y]) => (x < y ? -1 : 1)));
    save(`${DIR}${lang}.json`, sorted);
    save(NOT, [...not].sort());
    console.log(`${lang}: ${Object.keys(sorted).length} satır`);
  } else {
    const live = texts();
    console.log(`${live.size} metin`);
    for (const l of languages()) {
      const d = dict(l);
      const miss = {};
      for (const [k, f] of live) if (!(k in d)) miss[f.split('/')[1]] = (miss[f.split('/')[1]] ?? 0) + 1;
      console.log(`${l}: ${Object.values(miss).reduce((x, y) => x + y, 0)} eksik ${JSON.stringify(miss)}`);
    }
  }
}
if (process.argv[1]?.replaceAll('\\', '/').endsWith('dil/dil.mjs')) main(process.argv.slice(2));
