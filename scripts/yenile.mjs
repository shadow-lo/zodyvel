// `pnpm yenile`: geliştirme sürümünü tek komutla günceller ve açar.
// 1) Windows görev çubuğu gizliyse geri getirir, sonra açık Zodyvel'i kapatır (önce nazikçe, kapanmazsa zorla).
//    Çubuk geri gelmezse durur: Zodyvel'i kapatıp kullanıcıyı çubuksuz bırakmaz.
// 2) Kaynak, derlenmiş exe'den yeniyse `tauri build --no-bundle` çalıştırır.
// 3) copy-exe.mjs ile repo kökündeki Zodyvel.exe'yi günceller.
// 4) Repo kökündeki Zodyvel.exe'yi başlatır (Başlat menüsündeki kurulu sürümü değil) ve yolunu doğrular.
// `--derle`: kaynak değişmemiş olsa da derler.
import { execFileSync, execSync } from 'node:child_process';
import { existsSync, readdirSync, statSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { restoreTaskbar } from './gorev-cubugu.mjs';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const target = join(root, 'Zodyvel.exe');
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const run = (cmd) => execSync(cmd, { cwd: root, stdio: 'inherit' });

function zodyPids() {
  const out = execFileSync('tasklist', ['/FI', 'IMAGENAME eq Zodyvel.exe', '/FO', 'CSV', '/NH'], { encoding: 'utf8' });
  return out
    .split(/\r?\n/)
    .map((l) => l.split('","'))
    .filter((c) => c.length > 1 && /zodyvel\.exe/i.test(c[0]))
    .map((c) => Number(c[1]));
}

async function closeZody() {
  if (!restoreTaskbar(target, { running: zodyPids().length > 0 })) {
    throw new Error("Windows görev çubuğu geri getirilemedi, Zodyvel kapatılmadı. Tepsideki Zodyvel simgesinden 'Windows görev çubuğunu geri getir'i seçip yeniden dene.");
  }
  if (zodyPids().length === 0) return console.log('Zodyvel kapalı.');
  console.log('Zodyvel kapatılıyor...');
  try { execFileSync('taskkill', ['/IM', 'Zodyvel.exe'], { stdio: 'ignore' }); } catch {}
  for (let i = 0; i < 10 && zodyPids().length; i++) await sleep(500);
  if (zodyPids().length) {
    try { execFileSync('taskkill', ['/F', '/IM', 'Zodyvel.exe'], { stdio: 'ignore' }); } catch {}
    for (let i = 0; i < 10 && zodyPids().length; i++) await sleep(300);
  }
  if (zodyPids().length) throw new Error('Zodyvel kapatılamadı.');
}

function newestMtime(path) {
  if (!existsSync(path)) return 0;
  const s = statSync(path);
  if (!s.isDirectory()) return s.mtimeMs;
  let max = 0;
  for (const name of readdirSync(path)) {
    if (name === 'node_modules' || name === 'target' || name.startsWith('.')) continue;
    max = Math.max(max, newestMtime(join(path, name)));
  }
  return max;
}

function builtExe() {
  const meta = JSON.parse(
    execFileSync('cargo', ['metadata', '--format-version', '1', '--no-deps', '--manifest-path', join(root, 'src-tauri', 'Cargo.toml')], { encoding: 'utf8' }),
  );
  return join(meta.target_directory, 'release', 'zodyvel.exe');
}

function needsBuild() {
  if (process.argv.includes('--derle')) return true;
  const exe = builtExe();
  if (!existsSync(exe)) return true;
  const inputs = ['src', 'src-tauri/src', 'src-tauri/Cargo.toml', 'src-tauri/tauri.conf.json', 'src-tauri/capabilities', 'src-tauri/permissions', 'src-tauri/windows', 'package.json', 'vite.config.ts', 'vite.config.js'];
  // Her pencerenin kendi sayfası var (dock.html, widgets.html…): biri değişince de derlenir.
  inputs.push(...readdirSync(root).filter((name) => name.endsWith('.html')));
  const newest = Math.max(...inputs.map((p) => newestMtime(join(root, p))));
  return newest > statSync(exe).mtimeMs;
}

await closeZody();
if (needsBuild()) {
  console.log('Kaynak değişmiş, derleniyor...');
  run('pnpm tauri build --no-bundle');
} else {
  console.log('Derleme güncel, atlanıyor.');
}
run('node scripts/copy-exe.mjs');

// Start-Process ile başlatılır: doğrudan spawn, çıktı borusunu açık tutup komutun bitmesini engelliyordu.
execFileSync('powershell', ['-NoProfile', '-Command', `Start-Process -FilePath '${target.replace(/'/g, "''")}' -WorkingDirectory '${root.replace(/'/g, "''")}'`], { stdio: 'ignore' });
await sleep(2500);
const path = execFileSync(
  'powershell',
  ['-NoProfile', '-Command', "[Console]::OutputEncoding = [System.Text.Encoding]::UTF8; (Get-Process Zodyvel -ErrorAction SilentlyContinue | Select-Object -First 1).Path"],
  { encoding: 'utf8' },
).trim();
const norm = (p) => p.normalize('NFC').toLowerCase();
if (norm(path) !== norm(target)) {
  console.error(`Beklenmeyen süreç yolu: ${path || '(çalışmıyor)'}`);
  process.exit(1);
}
console.log(`Açık: ${path}`);
