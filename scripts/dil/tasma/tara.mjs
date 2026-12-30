// Taşma taraması: bütün ekranları her temada ve dilde açar, Türkçede olmayan yazı taşmalarını listeler, ekran görüntüsü alır.
//   node scripts/dil/tasma/tara.mjs [--ekran ada,dock] [--dil de,ja] [--tema tabs,pixel-candy] [--sahne ai] [--resim] [--yalniz-tr] [--cikti klasör]
// Önce sunucu: npx vite --config scripts/dil/tasma/vite.config.mjs. Çıktı: .ceviri/tasma/. Tarayıcı: tarayici.mjs.
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { SAHNELER } from './sahneler.mjs';
import { openBrowser } from './tarayici.mjs';

const ROOT = fileURLToPath(new URL('../../../', import.meta.url));
const arg = n => (process.argv.includes(`--${n}`) ? process.argv[process.argv.indexOf(`--${n}`) + 1]?.split(',') : null);
const OUT = join(ROOT, '.ceviri', 'tasma', arg('cikti')?.[0] ?? '');
const BASE = `http://127.0.0.1:${process.env.KAPI ?? 1437}`;
const LANGS = process.argv.includes('--yalniz-tr') ? [] : arg('dil') ?? ['de', 'ru', 'ja', 'ko', 'zh'];
const shots = process.argv.includes('--resim');
const measure = readFileSync(new URL('./olc.js', import.meta.url), 'utf8');
// Saat sabit bir andan başlar ve çok yavaş akar: iki koşunun resimleri karşılaştırılabilir.
const CLOCK = `{ const D = Date, t0 = D.now(), base = new D(2026, 2, 4, 14, 20, 5).getTime(), now = () => Math.round(base + (D.now() - t0) / 50); globalThis.Date = class extends D { constructor(...a) { if (a.length) super(...a); else super(now()); } static now() { return now(); } }; }`;
const wait = ms => new Promise(r => setTimeout(r, ms));
mkdirSync(OUT, { recursive: true });

const browser = await openBrowser();
const { port } = browser;

async function tab() {
  const { webSocketDebuggerUrl, id } = await (await fetch(`http://127.0.0.1:${port}/json/new?about:blank`, { method: 'PUT' })).json();
  const ws = new WebSocket(webSocketDebuggerUrl);
  await new Promise(r => (ws.onopen = r));
  let n = 0;
  const pending = new Map();
  const errors = [];
  ws.onmessage = e => {
    const m = JSON.parse(e.data);
    if (m.id) {
      const p = pending.get(m.id);
      pending.delete(m.id);
      if (m.error) p.no(new Error(m.error.message));
      else p.ok(m.result);
    } else if (m.method === 'Runtime.exceptionThrown') errors.push(m.params.exceptionDetails.exception?.description ?? m.params.exceptionDetails.text);
  };
  // Tarayıcı ölürse bekleyen komutlar asılı kalmaz, deneme hatayla biter.
  ws.onclose = () => pending.forEach(p => p.no(new Error('tarayıcı bağlantısı koptu')));
  const cdp = (method, params = {}) => new Promise((ok, no) => (pending.set(++n, { ok, no }), ws.send(JSON.stringify({ id: n, method, params }))));
  await cdp('Page.enable');
  await cdp('Runtime.enable');
  const run = async expression => {
    const r = await cdp('Runtime.evaluate', { expression, awaitPromise: true, returnByValue: true });
    if (r.exceptionDetails) throw new Error(r.exceptionDetails.exception?.description ?? r.exceptionDetails.text);
    return r.result.value;
  };
  return { cdp, run, errors, close: () => fetch(`http://127.0.0.1:${port}/json/close/${id}`) };
}

/** Bir ekranı bir temada ve dilde açar, sahnelerini sırayla ölçer. */
async function visit(screen, theme, lang) {
  const t = await tab();
  const found = {};
  try {
    await t.cdp('Emulation.setDeviceMetricsOverride', { width: screen.w, height: screen.h, deviceScaleFactor: 1, mobile: false });
    await t.cdp('Page.addScriptToEvaluateOnNewDocument', { source: `${CLOCK}globalThis.__yanit = ${JSON.stringify(screen.reply?.(theme) ?? {})};` });
    const url = `${BASE}/${screen.page}?lang=${lang}${screen.query?.(theme) ?? ''}`;
    await t.cdp('Page.navigate', { url });
    for (let i = 0; i < 300; i++) {
      await wait(150);
      if (await t.run(`document.readyState === 'complete' && !!(${screen.ready ?? "document.querySelector('#app')?.children.length"})`).catch(() => false)) break;
      if (i === 299) throw new Error(`açılmadı: ${url}\n${t.errors.join('\n')}`);
    }
    if (screen.setup) await t.run(`(async () => { ${screen.setup(theme)} })()`);
    await wait(500);
    const only = arg('sahne');
    for (const [name, code] of Object.entries(screen.scenes ?? { '': '' })) {
      if (only && !only.some(o => name.includes(o))) continue;
      try {
        if (code) await t.run(`(async () => { ${code} })()`);
      } catch (e) {
        console.log(`! ${screen.id}/${theme}/${lang}/${name}: ${String(e.message).split('\n')[0]}`);
        continue;
      }
      await wait(screen.settle ?? 750);
      // Yoğun makinede içerik geç gelir: yerleşim üst üste iki kez aynı kalana kadar beklenir.
      const shape = `[...document.querySelectorAll('body *')].reduce((n, e) => { const r = e.getBoundingClientRect(); return (n * 31 + r.width * 7 + r.x + r.y * 3) % 1e9; }, document.body.innerText.length)`;
      for (let i = 0, last = null, same = 0; i < 15 && same < 2; i++) {
        const now = await t.run(shape);
        same = now === last ? same + 1 : 0;
        last = now;
        await wait(120);
      }
      found[name] = await t.run(measure);
      if (shots) {
        const { data } = await t.cdp('Page.captureScreenshot', { format: 'png', captureBeyondViewport: false });
        writeFileSync(join(OUT, `${screen.id}_${theme}_${name || 'tek'}_${lang}.png`), Buffer.from(data, 'base64'));
      }
    }
    if (t.errors.length) console.log(`! ${screen.id}/${theme}/${lang} hata: ${[...new Set(t.errors.map(e => process.env.IZ ? e : e.split('\n')[0]))].join(' | ').slice(0, process.env.IZ ? 3000 : 400)}`);
  } finally {
    await t.close();
  }
  return found;
}

const jobs = [];
for (const s of SAHNELER) if (!arg('ekran') || arg('ekran').includes(s.id)) for (const theme of s.themes) if (!arg('tema') || arg('tema').includes(theme)) jobs.push([s, theme]);
const all = [];
try {
  const queue = [...jobs];
  await Promise.all(
    Array.from({ length: 1 }, async () => {
      for (let job = queue.shift(); job; job = queue.shift()) {
        const [s, theme] = job;
        const base = await visit(s, theme, 'tr');
        const rest = [...LANGS];
        const next = async () => {
          const lang = rest.shift();
          if (!lang) return;
          const now = await visit(s, theme, lang);
          for (const [scene, list] of Object.entries(now)) {
            const known = new Set((base[scene] ?? []).map(f => `${f.kind}|${f.path}`));
            for (const f of list) if (!known.has(`${f.kind}|${f.path}`)) all.push({ screen: s.id, theme, scene, lang, ...f });
          }
          await next();
        };
        // Bir ekranın dilleri de yan yana ölçülür (tek ekran × üç dil: az bellekli bilgisayar yorulmasın).
        await Promise.all([next(), next(), next()]);
        if (process.argv.includes('--tr')) for (const [scene, list] of Object.entries(base)) for (const f of list) all.push({ screen: s.id, theme, scene, lang: 'tr', ...f });
      }
    }),
  );
} finally {
  await browser.close();
}
writeFileSync(join(OUT, 'bulgular.json'), JSON.stringify(all, null, 1));

// Özet: aynı öğe bütün tema ve dillerde tek satır. 'satir' ve 'nokta' bilgi içindir, yalnız dosyada durur.
const groups = new Map();
for (const f of all) {
  if (!process.argv.includes('--hepsi') && (f.kind === 'satir' || f.kind === 'nokta')) continue;
  const key = `${f.kind.padEnd(12)} ${f.screen}  ${f.at}`;
  const g = groups.get(key) ?? { scenes: new Set(), themes: new Set(), langs: new Set(), text: f.text, extra: f.extra };
  g.scenes.add(f.scene);
  g.themes.add(f.theme);
  g.langs.add(f.lang);
  groups.set(key, g);
}
for (const [key, g] of [...groups].sort(([a], [b]) => (a < b ? -1 : 1))) console.log(`${key}\n    [${[...g.scenes].slice(0, 6)}] {${[...g.themes]}} (${[...g.langs]}) "${g.text}" ${g.extra}`);
console.log(`${groups.size} yer`);
