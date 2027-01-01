// Taşma denemesinin sunucusu: arayüzün bütün metinleri seçili dilde sahte (ya da varsa gerçek) çeviriyle görünür.
//   npx vite --config scripts/dil/tasma/vite.config.mjs      sonra: node scripts/dil/tasma/tara.mjs
// Dil adresten seçilir: ?lang=de|ru|ja|ko|zh (sahte), ?lang=en|fr… sözlükten. SAHTE=0: eksik metin Türkçe kalır.
import { existsSync, readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { svelte } from '@sveltejs/vite-plugin-svelte';
import { rewrite } from '../ayikla.mjs';
import { dict, languages, texts } from '../dil.mjs';
import { FAKE, fake } from './sahte.mjs';

const ROOT = fileURLToPath(new URL('../../../', import.meta.url)).replaceAll('\\', '/');
const code = /^(linear|cubic-bezier)\(|^\$env:|^api\.github|^\p{Lu}$|^USD$/u; // arayüz yazısı olmayan sabitler
// SOZLUK=<klasör>: başka bir çalışma ağacındaki sözlükler (src/lib/i18n) birleştirilmeden denenir. KAPI: sunucu kapısı.
const real = lang => {
  const file = process.env.SOZLUK && `${process.env.SOZLUK}/${lang}.json`;
  return file && existsSync(file) ? JSON.parse(readFileSync(file, 'utf8')) : dict(lang);
};
const keys = new Set([...[...texts().keys()].filter(k => !code.test(k)), ...languages().flatMap(l => Object.keys(real(l)))]);
const words = lang => {
  const done = real(lang);
  if (process.env.SAHTE === '0' || !FAKE.includes(lang)) return done;
  return { ...Object.fromEntries([...keys].map(k => [k, fake(k, lang)])), ...done };
};

const plugin = {
  name: 'tasma-denemesi',
  enforce: 'pre',
  configureServer(server) {
    server.middlewares.use('/__sozluk', (req, res) => {
      res.setHeader('content-type', 'application/json; charset=utf-8');
      res.end(JSON.stringify(words(/^\/(\w+)/.exec(req.url)?.[1] ?? 'tr')));
    });
  },
  transform(code, id) {
    const file = id.replaceAll('\\', '/');
    if (file === `${ROOT}src/lib/i18n/index.ts`) {
      const out = code
        .replace(/const dict: Record<string, string> = .*;/, "const dict: Record<string, string> = lang === 'tr' ? {} : await (await fetch(`/__sozluk/${lang}`)).json();")
        .replace('return known(localStorage.getItem(KEY));', "return known(new URLSearchParams(location.search).get('lang'));");
      if (!out.includes('/__sozluk/') || !out.includes("get('lang')")) throw new Error('i18n/index.ts değişmiş: tasma/vite.config.mjs güncellenmeli');
      return { code: out, map: null };
    }
    // Ayar ve pencere verisi denemeden gelir (tara.mjs `__yanit`): Rust yokken `call` onu okur.
    if (file === `${ROOT}src/lib/ipc.ts`) code = code.replace('if (!inTauri) return undefined;', 'if (!inTauri) return (globalThis as any).__yanit?.[cmd];');
    if (!file.startsWith(`${ROOT}src/`) || file.includes('/i18n/') || !/\.(svelte|ts)$/.test(file)) return null;
    return rewrite(code, file, keys) ?? { code, map: null };
  },
};

export default {
  root: ROOT,
  configFile: false,
  cacheDir: `${ROOT}node_modules/.vite-tasma${process.env.KAPI ?? ''}`,
  plugins: [plugin, svelte()],
  define: { __LOGO__: 'true' },
  clearScreen: false,
  server: { host: '127.0.0.1', port: Number(process.env.KAPI ?? 1437), strictPort: true, hmr: false },
};
