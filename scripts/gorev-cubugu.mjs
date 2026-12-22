// Zodyvel zorla kapatılmadan önce Windows görev çubuğunu geri getirir (`pnpm yenile` kullanır).
// İşaret dosyası yoksa ve Zodyvel kapalıysa çubuk zaten bizce gizli değildir, hiçbir şey çalıştırılmaz. Zodyvel açıksa
// işaretin yokluğu kanıt değildir: başka bir uygulamanın içinden çalışan komut ayrı bir LOCALAPPDATA kopyası görebilir.
import { execFileSync } from 'node:child_process';
import { existsSync } from 'node:fs';
import { join } from 'node:path';

export const markerPath = (env = process.env) => join(env.LOCALAPPDATA ?? '', 'Zodyvel', 'taskbar-hidden.txt');

/** `true`: çubuk görünüyor (ya da hiç gizli değildi). `exe` çubuk görünene kadar bekler ve işareti kendisi siler. */
export function restoreTaskbar(
  exe,
  { running = false, marker = markerPath(), exists = existsSync, run = (file, args) => execFileSync(file, args, { stdio: 'ignore', timeout: 30_000 }) } = {},
) {
  if (!exists(marker) && !running) return true;
  if (!exists(exe)) return !exists(marker);
  try {
    run(exe, ['--taskbar-restore']);
  } catch {
    return false;
  }
  return !exists(marker);
}
