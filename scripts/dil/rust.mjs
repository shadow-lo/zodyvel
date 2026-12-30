// Rust metinlerinin çeviri aracı. Sözlük: src-tauri/lang/<dil>.json, anahtar Türkçe metin (src-tauri/src/lang.rs).
//   node scripts/dil/rust.mjs                      durum: dil dil eksik sayısı
//   node scripts/dil/rust.mjs liste <dil> [en]     eksikleri numaralı yazar (en: İngilizcesi yanında) → .ceviri/rust-<dil>.json
//   node scripts/dil/rust.mjs al <dil> <dosya>     "numara<TAB>çeviri" satırlarını sözlüğe katar
//   node scripts/dil/rust.mjs denetle              eksik ve fazla satır, yer tutucu hataları
import { existsSync, mkdirSync, readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';

const ROOT = fileURLToPath(new URL('../../', import.meta.url)).replaceAll('\\', '/');
const DIR = `${ROOT}src-tauri/lang/`;
const WORK = `${ROOT}.ceviri/`;
const save = (f, v) => writeFileSync(f, `${JSON.stringify(v, null, 1)}\n`);

export const languages = () => readdirSync(DIR).map(f => f.replace(/\.json$/, '')).sort();
export const dict = lang => (existsSync(`${DIR}${lang}.json`) ? JSON.parse(readFileSync(`${DIR}${lang}.json`, 'utf8')) : {});

const STR = String.raw`"((?:[^"\\]|\\[\s\S])*)"`;
/** Rust metin sabitinin değeri: kaçışlar ve satır sonundaki `\` (izleyen boşluklar atılır). */
const unescape = s =>
  s.replace(/\\(?:\r?\n\s*|u\{([0-9a-fA-F]+)\}|([\s\S]))/g, (_, hex, c) =>
    hex ? String.fromCodePoint(parseInt(hex, 16)) : c === undefined ? '' : ({ n: '\n', t: '\t', r: '\r', 0: '\0' }[c] ?? c));

/** Sınama modülleri ve tam satır yorumlar atılır. */
const code = s => s.replace(/#\[cfg\(test\)\]\s*(?:pub(?:\([^)]*\))? )?mod \w+ \{[\s\S]*?^\}/gm, '').replace(/^\s*\/\/.*$/gm, '');

const all = (s, re) => [...s.matchAll(re)].map(m => unescape(m[1]));
const CALLS = new RegExp(String.raw`(?<![\w.])(?:tr|key)\(\s*${STR}\s*,?\s*\)|(?<!\w)trf!\(\s*${STR}`, 'g');
export const calls = s => [...code(s).matchAll(CALLS)].map(m => unescape(m[1] ?? m[2]));

/** Türkçe kurulup uygulamada `lang::text` ile çevrilen metinler: köprü ve telefon kutuları `lang`'i bilmez. */
const OUTSIDE = ['src-tauri/hook/src/denied.rs', ...['attest', 'devices', 'server', 'xfer', 'discovery', 'proto'].map(f => `src-tauri/phone-proto/src/${f}.rs`)];
/** `denied.rs` aracın İngilizce gerekçelerini de tanır; onlar gösterilmez. */
const sentence = t => !/^(Classifier|Auto mode) /.test(t) && !/\{[^}]*\}/.test(t) && ((/[çğıöşüÇĞİÖŞÜ]/.test(t) && /^\p{Lu}|\p{L} \p{L}/u.test(t)) || /^\p{Lu}\p{Ll}+( \p{Ll}+)+\.?$/u.test(t));

/** Anahtar → ilk geçtiği dosya. */
export function texts() {
  const out = new Map();
  const add = (keys, f) => keys.forEach(k => k && !out.has(k) && out.set(k, f));
  const files = readdirSync(`${ROOT}src-tauri/src`, { recursive: true }).map(f => String(f).replaceAll('\\', '/')).filter(f => f.endsWith('.rs') && f !== 'lang.rs').sort();
  for (const f of ['lang.rs', ...files]) {
    const s = readFileSync(`${ROOT}src-tauri/src/${f}`, 'utf8');
    add(calls(s), f);
    if (f === 'actions/spec.rs') {
      // Onay kartı: eylemin başlığı ve değer adları. `internal(…)` başlıkları gösterilmez.
      add(all(code(s), new RegExp(String.raw`(?<!\w)act\("[^"]*", "[^"]*", ${STR}`, 'g')), f);
      add(all(code(s), new RegExp(String.raw`(?<!\w)(?:arg|opt)\("[^"]*", ${STR}`, 'g')), f);
    }
  }
  for (const f of OUTSIDE) if (existsSync(ROOT + f)) add(all(code(readFileSync(ROOT + f, 'utf8')), new RegExp(STR, 'g')).filter(sentence), f.slice(10));
  return out;
}

const holes = s => [...new Set(s.match(/\{\d\}/g) ?? [])].sort().join();
export function problems(lang, live = texts()) {
  const d = dict(lang);
  const out = [...live.keys()].filter(k => !(k in d)).map(k => `${lang}: eksik: ${k}`);
  for (const [key, text] of Object.entries(d)) {
    if (!live.has(key)) out.push(`${lang}: kaynakta yok: ${key}`);
    // Değersiz metinde "|" çoğul ayırıcı değildir.
    for (const form of holes(key) ? text.split('|') : [text]) if (!form || holes(form) !== holes(key)) out.push(`${lang}: yer tutucu farklı: ${key} → ${text}`);
  }
  return out;
}

function main([cmd, lang, a]) {
  const live = texts();
  const flat = s => s.replaceAll('\n', '⏎');
  if (cmd === 'denetle') {
    const bad = languages().flatMap(l => problems(l, live));
    console.log(bad.join('\n') || 'temiz');
    process.exitCode = bad.length ? 1 : 0;
  } else if (cmd === 'liste') {
    const d = dict(lang);
    const en = a === 'en' ? dict('en') : {};
    const todo = [...live].filter(([k]) => !(k in d));
    mkdirSync(WORK, { recursive: true });
    save(`${WORK}rust-${lang}.json`, todo.map(([k]) => k));
    let last = '';
    todo.forEach(([k, f], n) => {
      if (f !== last) console.log(`# ${(last = f)}`);
      console.log(`${n} ${flat(k)}${en[k] ? ` ⇒ ${flat(en[k])}` : ''}`);
    });
  } else if (cmd === 'al') {
    const keys = JSON.parse(readFileSync(`${WORK}rust-${lang}.json`, 'utf8'));
    const d = dict(lang);
    for (const line of readFileSync(a, 'utf8').split(/\r?\n/).filter(Boolean)) {
      const m = /^(\d+)\t(.*)$/.exec(line);
      const key = m && keys[Number(m[1])];
      if (!key || !m[2].trim()) throw new Error(`anlaşılmayan satır: ${line}`);
      // Baştaki ve sondaki boşluk anahtardan alınır.
      d[key] = /^\s*/.exec(key)[0] + m[2].replaceAll('⏎', '\n').trim() + /\s*$/.exec(key)[0];
    }
    const kept = Object.entries(d).filter(([k]) => live.has(k)).sort(([x], [y]) => (x < y ? -1 : 1));
    save(`${DIR}${lang}.json`, Object.fromEntries(kept));
    console.log(`${lang}: ${kept.length} satır`);
  } else {
    console.log(`${live.size} metin`);
    for (const l of languages()) console.log(`${l}: ${problems(l, live).length} sorun`);
  }
}
if (process.argv[1]?.replaceAll('\\', '/').endsWith('dil/rust.mjs')) main(process.argv.slice(2));
