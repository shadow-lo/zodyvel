import { describe, expect, it } from 'vitest';
// @ts-expect-error düz betik, tür dosyası yok
import { markerPath, restoreTaskbar } from '../scripts/gorev-cubugu.mjs';

const EXE = 'Zodyvel.exe';
const MARKER = 'isaret';

function scene(files: string[], onRun: (files: Set<string>) => void = () => {}, running = false) {
  const set = new Set(files);
  const calls: string[][] = [];
  const ok = restoreTaskbar(EXE, {
    running,
    marker: MARKER,
    exists: (p: string) => set.has(p),
    run: (file: string, args: string[]) => {
      calls.push([file, ...args]);
      onRun(set);
    },
  });
  return { ok, calls };
}

describe('yenile: çubuğu kapatmadan önce geri getir', () => {
  it('çubuk gizli değilse hiçbir şey çalıştırmaz', () => {
    expect(scene([EXE])).toEqual({ ok: true, calls: [] });
  });

  it('gizliyse geri getirir ve işaretin silindiğini doğrular', () => {
    expect(scene([EXE, MARKER], (s) => s.delete(MARKER))).toEqual({ ok: true, calls: [[EXE, '--taskbar-restore']] });
  });

  it('Zodyvel açıkken işaret görünmese de kurtarmayı çalıştırır', () => {
    expect(scene([EXE], () => {}, true)).toEqual({ ok: true, calls: [[EXE, '--taskbar-restore']] });
    expect(scene([EXE], () => { throw new Error('çıkış kodu 1'); }, true).ok).toBe(false);
  });

  it('işaret kaldıysa, komut hata verdiyse ya da exe yoksa başarısız sayar', () => {
    expect(scene([EXE, MARKER]).ok).toBe(false);
    expect(scene([EXE, MARKER], () => { throw new Error('çıkış kodu 1'); }).ok).toBe(false);
    expect(scene([MARKER])).toEqual({ ok: false, calls: [] });
  });

  it('işaret dosyasının yeri uygulamayla aynı', () => {
    expect(markerPath({ LOCALAPPDATA: 'L' }).replaceAll('\\', '/')).toBe('L/Zodyvel/taskbar-hidden.txt');
  });
});
