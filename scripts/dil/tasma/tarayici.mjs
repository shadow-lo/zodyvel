// Denemenin görünmez tarayıcısı: Playwright'ın penceresiz Chromium'u (chrome-headless-shell). Edge kullanılmaz; o,
// görünmez kipte de pencere kurar ve bunlar Alt+Tab'a düşebilir. Başka yol: TARAYICI=<exe>.
// Kapatmayı ayrı bir bekçi süreç yapar (bekci.mjs): deneme bitince, hata verince ya da zorla kapatılınca tarayıcıyı
// alt süreçleriyle kapatır ve yalnız bu koşunun profilini siler.
import { spawn } from 'node:child_process';
import { existsSync, mkdtempSync, readdirSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { basename, join } from 'node:path';
import { fileURLToPath } from 'node:url';

function find() {
  if (process.env.TARAYICI) return process.env.TARAYICI;
  const root = join(process.env.LOCALAPPDATA ?? '', 'ms-playwright');
  const dirs = existsSync(root) ? readdirSync(root).filter(d => d.startsWith('chromium_headless_shell-')).sort().reverse() : [];
  const exe = dirs.map(d => join(root, d, 'chrome-headless-shell-win64', 'chrome-headless-shell.exe')).find(existsSync);
  if (!exe) throw new Error('chrome-headless-shell yok: npx playwright install chromium --only-shell, ya da TARAYICI=<exe>');
  return exe;
}

export async function openBrowser() {
  const exe = find();
  const profile = mkdtempSync(join(tmpdir(), 'zodyvel-tasma-'));
  spawn(process.execPath, [fileURLToPath(new URL('./bekci.mjs', import.meta.url)), profile, basename(exe), String(process.pid)], { detached: true, windowsHide: true, stdio: 'ignore' });
  const close = async () => {
    writeFileSync(join(profile, 'bitti'), '');
    for (let i = 0; i < 150 && existsSync(profile); i++) await new Promise(r => setTimeout(r, 200));
    if (existsSync(profile)) console.error(`! tarayıcı kapanmadı ya da profil silinemedi: ${profile}`);
  };
  // 3 ve 4: hata ayıklama borusu. Kullanılmaz; bekçi de ölürse boru kopunca tarayıcı kendiliğinden kapanır.
  const edge = spawn(
    exe,
    ['--headless', '--remote-debugging-port=0', '--remote-debugging-pipe', `--user-data-dir=${profile}`, '--no-first-run', '--hide-scrollbars=false', '--disable-extensions', 'about:blank'],
    { windowsHide: true, stdio: ['ignore', 'ignore', 'pipe', 'pipe', 'pipe'] },
  );
  for (const pipe of [edge.stdio[3], edge.stdio[4]]) pipe.on('error', () => {});
  try {
    const port = await new Promise((ok, no) => {
      let log = '';
      const late = setTimeout(() => no(new Error(`tarayıcı açılmadı\n${log}`)), 30000);
      edge.stderr.on('data', d => {
        const m = /ws:\/\/127\.0\.0\.1:(\d+)/.exec((log += d));
        if (m) (clearTimeout(late), ok(m[1]));
      });
      edge.on('error', no);
      edge.on('exit', () => no(new Error(`tarayıcı kapandı\n${log}`)));
    });
    return { port, profile, close };
  } catch (e) {
    await close();
    throw e;
  }
}
