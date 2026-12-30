import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
// @ts-expect-error: geliştirme aracı, tür dosyası yok
import { calls, languages, problems, texts } from '../scripts/dil/rust.mjs';
// @ts-expect-error: derleme betiği, tür dosyası yok
import { languages as uiLanguages } from '../scripts/dil/dil.mjs';

describe('Rust metinleri', () => {
  it('çağrılardaki metni kaçışlarıyla okur, sınama modülünü atlar', () => {
    const src = 'tr("Aç"); trf!("\\"{0}\\" yok\\n", x); const A: &str = key("Sol \\\n    sağ");\n// tr("yorum")\n#[cfg(test)]\nmod tests {\n    fn a() { tr("sınama"); }\n}\n';
    expect(calls(src)).toEqual(['Aç', '"{0}" yok\n', 'Sol sağ']);
  });
  it('sözlüklerde eksik, fazla ya da yer tutucusu bozuk satır yok', () => {
    const live = texts();
    expect(live.size).toBeGreaterThan(900);
    expect(languages().flatMap((l: string) => problems(l, live))).toEqual([]);
  });
  it('arayüzde olan her dil Rust tarafında da var ve gömülü', () => {
    expect(languages()).toEqual(expect.arrayContaining(uiLanguages()));
    const files = /const FILES[\s\S]*?\];/.exec(readFileSync('src-tauri/src/lang.rs', 'utf8'))![0];
    expect([...files.matchAll(/\("(\w+)", include_str!\("\.\.\/lang\/(\w+)\.json"\)\)/g)].map(m => [m[1], m[2]])).toEqual(languages().map((l: string) => [l, l]));
  });
});
