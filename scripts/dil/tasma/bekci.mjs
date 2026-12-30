// tarayici.mjs'in bekçisi: deneme bitince (profildeki `bitti` dosyası) ya da denemenin süreci ölünce komut satırında bu profil geçen tarayıcı
// süreçlerini kapatır, sonra profili siler. Profil adı her koşuda rastgele: başka tarayıcıya dokunmaz.
import { spawn, spawnSync } from 'node:child_process';
import { existsSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { basename, dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const profile = resolve(process.argv[2] ?? '');
const name = basename(profile);
const exe = process.argv[3] ?? '';
const owner = Number(process.argv[4]);
if (!/^zodyvel-tasma-\w{6}$/.test(name) || !/^[\w.-]+\.exe$/.test(exe) || !(owner > 0) || dirname(profile) !== resolve(tmpdir())) process.exit(1);

// Kendini bir kez daha başlatıp çıkar: ebeveyni kalmayan bekçi, süreç ağacıyla kapatmada (taskkill /T) ölmez.
if (process.argv[5] !== 'nobet') {
  spawn(process.execPath, [fileURLToPath(import.meta.url), profile, exe, String(owner), 'nobet'], { detached: true, windowsHide: true, stdio: 'ignore' }).unref();
  process.exit(0);
}

const alive = () => {
  try {
    return process.kill(owner, 0);
  } catch {
    return false;
  }
};
while (alive() && !existsSync(join(profile, 'bitti'))) await new Promise(r => setTimeout(r, 300));

const kill = `Get-CimInstance Win32_Process -Filter "Name='${exe}' AND CommandLine LIKE '%${name}%'" | ForEach-Object { Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue }`;
for (let i = 0; i < 8; i++) {
  spawnSync('powershell.exe', ['-NoProfile', '-NonInteractive', '-Command', kill], { windowsHide: true, stdio: 'ignore' });
  try {
    rmSync(profile, { recursive: true, force: true, maxRetries: 3, retryDelay: 200 });
    break;
  } catch {
    // Tarayıcı dosyayı henüz bırakmadı.
  }
}
