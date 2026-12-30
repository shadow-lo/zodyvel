// W6a (DERIN 6.1): pencere başına izin listesi. Her pencerenin giriş dosyasından import ağacı izlenir; erişilen
// dosyalarda geçen ve Rust'ta kayıtlı komut adı olan her dizge o pencereye izin verilir (fazla vermek eksik vermekten
// iyidir: eksik izin sessizce bozuk özellik demek). Çıktı: `src-tauri/capabilities/<pencere>.json`.
//   node scripts/capabilities.mjs          → dosyaları yazar
//   node scripts/capabilities.mjs --check  → güncel değilse 1 ile çıkar (testler kullanır)
import { readFileSync, writeFileSync, existsSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '..');

/** Pencere etiketi → giriş dosyası ve açıklama. */
export const WINDOWS = {
  island: { entry: 'src/island/main.ts', desc: 'Ada' },
  settings: { entry: 'src/settings/main.ts', desc: 'Ayarlar penceresi' },
  update: { entry: 'src/update/main.ts', desc: 'Güncelleme penceresi' },
  'remote-frame': { entry: 'src/frame/main.ts', desc: 'Uzaktan Kontrol çerçevesi' },
  ask: { entry: 'src/ask/main.ts', desc: "Zody'ye sor çubuğu" },
  cember: { entry: 'src/cember/main.ts', desc: 'Çember menü' },
  start: { entry: 'src/start/main.ts', desc: 'Başlat menüsü' },
  widgets: { entry: 'src/widgets/main.ts', desc: "Masaüstü widget'ları" },
  'widgets-drawer': { entry: 'src/widgets/drawer-main.ts', desc: "Masaüstü widget çekmecesi" },
  // D3b: her ekranın dock penceresi aynı arayüz (`dock-at-<ekran>`, src-tauri/src/dock/screens.rs).
  dock: { entry: 'src/dock/main.ts', desc: 'Dock', also: ['dock-at-*'] },
  'dock-flyout': { entry: 'src/dock/flyout/main.ts', desc: 'Dock paneli' },
  'dock-preview': { entry: 'src/dock/preview/main.ts', desc: 'Dock pencere önizlemesi' },
};

/** `generate_handler![...]` içindeki komut adları (yolun son parçası). */
export function commands() {
  const main = readFileSync(join(root, 'src-tauri/src/main.rs'), 'utf8');
  const block = main.slice(main.indexOf('generate_handler!['), main.indexOf('])', main.indexOf('generate_handler![')));
  return [...block.matchAll(/([a-z_0-9]+)\s*,?\s*$/gm)].map(m => m[1]).filter(n => n !== 'generate_handler');
}

function resolveImport(from, spec) {
  if (!spec.startsWith('.')) return null;
  const base = resolve(dirname(from), spec);
  for (const c of [base, `${base}.ts`, `${base}.svelte`, `${base}.svelte.ts`, `${base}.js`, join(base, 'index.ts')]) {
    if (existsSync(c) && !c.endsWith('/') && /\.(ts|js|svelte)$/.test(c)) return c;
  }
  return null;
}

function reachable(entry) {
  const seen = new Set();
  const stack = [join(root, entry)];
  while (stack.length) {
    const f = stack.pop();
    if (seen.has(f)) continue;
    seen.add(f);
    // Yalnız tarayıcı önizlemesinde çalışan içe aktarma (`import.meta.env.DEV && …`) uygulama derlemesine girmez: örnek
    // veri dosyası bütün adanın komutlarını (onay verme, ayar yazma) widget pencerelerine açmasın.
    const text = readFileSync(f, 'utf8').replace(/^\s*if \(import\.meta\.env\.DEV\b.*import\(.*$/gm, '');
    for (const m of text.matchAll(/(?:import|export)[^'"`]*?from\s*['"]([^'"]+)['"]|import\s*\(\s*['"]([^'"]+)['"]\s*\)|import\s+['"]([^'"]+)['"]/g)) {
      const r = resolveImport(f, m[1] ?? m[2] ?? m[3]);
      if (r) stack.push(r);
    }
  }
  return [...seen];
}

export function build() {
  const known = new Set(commands());
  const out = {};
  for (const [label, { entry, desc, also = [] }] of Object.entries(WINDOWS)) {
    const used = new Set();
    for (const f of reachable(entry)) {
      // Yorumlar atılır (belgelerde geçen komut adı izin sayılmasın); `https://` gibi dizgiler korunur.
      const code = readFileSync(f, 'utf8')
        .replace(/\/\*[\s\S]*?\*\//g, '')
        .replace(/<!--[\s\S]*?-->/g, '')
        .replace(/(^|\s)\/\/.*$/gm, '$1');
      for (const m of code.matchAll(/['"`]([a-z][a-z0-9_]+)['"`]/g)) if (known.has(m[1])) used.add(m[1]);
    }
    const permissions = ['core:event:default', 'core:app:default', ...[...used].sort().map(c => `allow-${c.replaceAll('_', '-')}`)];
    out[label] = `${JSON.stringify(
      {
        $schema: '../gen/schemas/desktop-schema.json',
        identifier: label,
        description: `${desc}: yalnız kendi arayüzünün çağırdığı komutlar (scripts/capabilities.mjs üretir, elle değiştirme)`,
        windows: [label, ...also],
        permissions,
      },
      null,
      2,
    )}\n`;
  }
  return out;
}

if (process.argv[1] && fileURLToPath(import.meta.url) === resolve(process.argv[1])) {
  const files = build();
  let stale = false;
  for (const [label, text] of Object.entries(files)) {
    const path = join(root, 'src-tauri/capabilities', `${label}.json`);
    const old = existsSync(path) ? readFileSync(path, 'utf8') : '';
    if (old === text) continue;
    stale = true;
    if (!process.argv.includes('--check')) writeFileSync(path, text);
  }
  if (process.argv.includes('--check') && stale) {
    console.error('İzin dosyaları güncel değil: node scripts/capabilities.mjs');
    process.exit(1);
  }
}
