// Arayüz metinlerini kaynaktan ayıklar ve çeviri çağrısına çevirir. Kaynak Türkçe kalır: anahtar, Türkçe metnin
// kendisidir ("{0}" yer tutuculu). Aynı ayıklama iki yerde çalışır: derlemede (eklenti.mjs) ve sayımda (dil.mjs).

import { readFileSync } from 'node:fs';
import MagicString from 'magic-string';
import { parse } from 'svelte/compiler';

/** Metni kullanıcıya görünen HTML öznitelikleri. Bileşenlere verilen özniteliklerin hepsine bakılır. */
const ATTRS = new Set(['title', 'aria-label', 'aria-description', 'aria-valuetext', 'aria-roledescription', 'placeholder', 'alt', 'label']);
/** İlk değeri metin değil ad olan çağrılar (komut, olay, günlük). */
const NAME_CALLS = new Set(['call', 'callOrThrow', 'callRaw', 'on', 'send', 'emit', 'listen', 'invoke', 'getItem', 'setItem', 'querySelector', 'querySelectorAll', 'getElementById', 'addEventListener']);
/** Harf büyütme ve sıralama: `'tr'` yerine seçili dil geçer. */
const LOCALE_CALLS = new Set(['toLocaleUpperCase', 'toLocaleLowerCase', 'localeCompare', 'Collator']);
/** Kullanıcının yazdığı cümleyi çözen dosyalar: içlerindeki kelimeler dilbilgisi verisidir, çevrilmez. */
export const GRAMMAR = [/src\/lib\/komut\/\w+\.ts$/, /src\/lib\/(search|calc)\.ts$/];
/** Tarayıcı önizlemesinin örnek verisi: yayına girmez. */
export const DEMO = [/src\/lib\/demo\.ts$/, /src\/(dock|settings\/cember)\/demo\.ts$/, /src\/(start|widgets)\/preview\.ts$/];

/** Aynı Türkçe kelime iki yerde ayrı şey demekse (Kapat: pencere / bilgisayar) sözlükte "Kapat@@Power" satırı o dosyaya özeldir. */
export const own = (key, id) => `${key}@@${/([^/]+?)(\.svelte)?(\.ts)?$/.exec(id)[1]}`;

/** Kimliğe benzediği için aşağıdaki sınamadan geçmeyen gerçek yazılar ("{0} dk", "bitti@@sources"): elle listelenir. */
export const EXTRA = new Set(JSON.parse(readFileSync(new URL('./metin.json', import.meta.url), 'utf8')));

const LETTER = /\p{L}/u;
const TURKISH = /[çğıöşüÇĞİÖŞÜ]/;
const squeeze = s => s.replace(/[ \t\r\n]+/g, ' ');
/** Koddaki sabit bir metin arayüz yazısı olabilir mi? Küçük harfli tek ASCII kelime kimliktir ('mail', 'ada'). */
const looksShown = s => LETTER.test(s) && (TURKISH.test(s) || /^\P{L}*\p{Lu}/u.test(s) || /\p{L}.* |%/u.test(s));

const nameOf = callee => (callee?.type === 'Identifier' ? callee.name : callee?.type === 'MemberExpression' && !callee.computed ? callee.property.name : '');

/**
 * @returns {{ items: { key: string, start: number, kind: string, edits: [number, number, string][] }[],
 *   locales: { start: number, end: number, tag: string }[], suspects: { text: string, start: number }[], ast: any }}
 */
export function scan(code, id) {
  const svelte = id.endsWith('.svelte');
  const head = svelte ? '' : '<script lang="ts" module>';
  const src = svelte ? code : `${head}${code}</script>`;
  const ast = parse(src, { modern: true });
  const items = [];
  const locales = [];
  const suspects = [];
  const at = n => n - head.length;
  const listed = key => EXTRA.has(key) || EXTRA.has(own(key, id));
  const keyOf = parts => {
    let n = 0;
    return parts.map(p => (p.expr ? `{${n++}}` : p.text)).join('');
  };

  /** Parçalar: metin ya da ifade. Metin yoksa (yalnız işaret ve sayı) anahtar sayılmaz. */
  function template(parts, open, close, kind) {
    const key = keyOf(parts);
    const exprs = parts.filter(p => p.expr).map(p => p.expr);
    if (!LETTER.test(parts.map(p => p.text ?? '').join('')) && !(exprs.length && key.includes('%')) && !listed(key)) return;
    const start = open.at;
    const end = close.at;
    const edits = [];
    const lead = `${open.text}__t(${JSON.stringify(key)}`;
    if (!exprs.length) edits.push([start, end, `${lead})${close.text}`]);
    else {
      edits.push([start, exprs[0].start, `${lead}, `]);
      for (let i = 1; i < exprs.length; i++) edits.push([exprs[i - 1].end, exprs[i].start, ', ']);
      edits.push([exprs.at(-1).end, end, `)${close.text}`]);
    }
    items.push({ key, start: at(start), kind, edits: edits.map(([a, b, t]) => [at(a), at(b), t]) });
  }

  function literal(node, text) {
    if (looksShown(text) || listed(text)) template([{ text }], { at: node.start, text: '' }, { at: node.end, text: '' }, 'kod');
  }

  /** Yan yana duran yazı ve ifadeler tek metindir: İngilizcede kelime sırası değişebilsin. */
  function run(nodes) {
    let group = [];
    const flush = () => {
      const list = group;
      group = [];
      const texts = list.filter(n => n.type === 'Text');
      if (!texts.length) return;
      // Baştaki ve sondaki boşluk (satır başı girintisi) yerinde kalır.
      const parts = list.map(n => (n.type === 'Text' ? { text: squeeze(n.data), node: n } : { expr: n.expression, node: n }));
      let start = list[0].start;
      let end = list.at(-1).end;
      const first = parts[0];
      const last = parts.at(-1);
      if (first.text !== undefined) {
        start += /^[ \t\r\n]*/.exec(first.node.raw)[0].length;
        first.text = first.text.replace(/^ /, '');
      }
      if (last.text !== undefined) {
        end -= /[ \t\r\n]*$/.exec(last.node.raw)[0].length;
        last.text = last.text.replace(/ $/, '');
      }
      if (start < end) template(parts, { at: start, text: '{' }, { at: end, text: '}' }, 'yazı');
    };
    for (const n of nodes) {
      if (n.type === 'Text' || n.type === 'ExpressionTag') group.push(n);
      else flush();
    }
    flush();
  }

  function attribute(node, component) {
    if (node.value === true) return;
    const values = Array.isArray(node.value) ? node.value : [node.value];
    if (!values.some(v => v.type === 'Text')) return;
    const text = values.map(v => (v.type === 'Text' ? v.data : '')).join('');
    const parts = values.map(v => (v.type === 'Text' ? { text: squeeze(v.data) } : { expr: v.expression }));
    if (component ? !looksShown(text) && !listed(keyOf(parts)) : !ATTRS.has(node.name)) return;
    const from = src.indexOf('=', node.start) + 1;
    template(
      parts,
      { at: from, text: '{' },
      { at: node.end, text: '}' },
      'öznitelik',
    );
  }

  const suspect = node => {
    if (node?.type === 'Identifier' && TURKISH.test(node.name)) suspects.push({ text: node.name, start: at(node.start) });
  };

  function visit(node, parent) {
    if (!node || typeof node !== 'object') return;
    if (Array.isArray(node)) return node.forEach(n => visit(n, parent));
    if (typeof node.type !== 'string') return;
    switch (node.type) {
      case 'ImportDeclaration':
      case 'ExportAllDeclaration':
      case 'StyleSheet':
      case 'Comment':
      case 'TaggedTemplateExpression':
      case 'ImportExpression':
        return;
      case 'ExportNamedDeclaration':
        return visit(node.declaration, node);
      case 'Literal':
        if (typeof node.value === 'string') literal(node, node.value);
        return;
      case 'TemplateLiteral': {
        const parts = [];
        node.quasis.forEach((q, i) => {
          if (q.value.cooked) parts.push({ text: q.value.cooked });
          if (node.expressions[i]) parts.push({ expr: node.expressions[i] });
        });
        const text = parts.map(p => p.text ?? '').join('');
        if (looksShown(text) || (node.expressions.length && text.trim() === '%') || listed(keyOf(parts))) template(parts, { at: node.start, text: '' }, { at: node.end, text: '' }, 'kod');
        return visit(node.expressions, node);
      }
      case 'Property':
      case 'PropertyDefinition':
        if (node.computed) visit(node.key, node);
        else suspect(node.key);
        return visit(node.value, node);
      case 'MemberExpression':
        visit(node.object, node);
        if (node.computed && node.property.type !== 'Literal') visit(node.property, node);
        return;
      case 'NewExpression':
      case 'CallExpression': {
        const name = nameOf(node.callee);
        if (node.callee.type === 'MemberExpression' && node.callee.object.name === 'console') return;
        if (name === 't') {
          // Elle yazılmış çağrı: yalnız sayılır, değiştirilmez.
          const key = node.arguments[0];
          if (key?.type === 'Literal') items.push({ key: key.value, start: at(key.start), kind: 'elle', edits: [] });
          return visit(key?.type === 'Literal' ? node.arguments.slice(1) : node.arguments, node);
        }
        visit(node.callee, node);
        node.arguments.forEach((a, i) => {
          if (a.type === 'Literal' && a.value === 'tr-TR') locales.push({ start: at(a.start), end: at(a.end), tag: '__locale' });
          else if (a.type === 'Literal' && a.value === 'tr' && LOCALE_CALLS.has(name)) locales.push({ start: at(a.start), end: at(a.end), tag: '__lang' });
          else if (i === 0 && a.type === 'Literal' && NAME_CALLS.has(name)) return;
          else visit(a, node);
        });
        return;
      }
      case 'Fragment':
        run(node.nodes);
        break;
      case 'Component':
      case 'SvelteComponent':
        node.attributes.forEach(a => a.type === 'Attribute' && attribute(a, true));
        break;
      case 'RegularElement':
        node.attributes.forEach(a => a.type === 'Attribute' && attribute(a, false));
        break;
      default:
        // Tür yazımı ('a' | 'b') çalışma anında yoktur; değeri saran biçimler (as, satisfies, !) gezilir.
        if (node.type.startsWith('TS') && !['TSAsExpression', 'TSSatisfiesExpression', 'TSNonNullExpression'].includes(node.type)) return;
    }
    for (const [k, v] of Object.entries(node)) {
      if (k === 'type' || k === 'typeAnnotation' || k === 'leadingComments' || k === 'trailingComments' || k === 'metadata' || k === 'loc') continue;
      if (v && typeof v === 'object') visit(v, node);
    }
  }

  visit(ast.module, null);
  visit(ast.instance, null);
  visit(ast.fragment, null);
  return { items, locales, suspects, ast };
}

/** Sözlükte olan metinleri çağrıya çevirir; değişiklik yoksa `null`. */
export function rewrite(code, id, keys) {
  if (GRAMMAR.some(r => r.test(id)) || DEMO.some(r => r.test(id))) return null;
  const { items, locales, ast } = scan(code, id);
  const used = items.filter(i => keys.has(own(i.key, id)) || keys.has(i.key));
  if (!used.length && !locales.length) return null;
  const s = new MagicString(code);
  for (const { key, edits } of used) {
    const name = keys.has(own(key, id)) ? own(key, id) : key;
    edits.forEach(([a, b, text], i) => s.update(a, b, i ? text : text.replace(JSON.stringify(key), () => JSON.stringify(name))));
  }
  for (const l of locales) s.update(l.start, l.end, l.tag);
  const load = `import { t as __t, lang as __lang, locale as __locale } from '/src/lib/i18n/index.ts';`;
  if (!id.endsWith('.svelte')) s.prepend(load);
  else {
    const script = ast.module ?? ast.instance;
    if (script) s.appendLeft(script.content.start, load);
    else s.prepend(`<script lang="ts">${load}</script>\n`);
  }
  return { code: s.toString(), map: s.generateMap({ source: id, hires: true, includeContent: true }) };
}
