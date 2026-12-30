import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
// @ts-expect-error: derleme betiği, tür dosyası yok
import { rewrite, scan } from '../scripts/dil/ayikla.mjs';
// @ts-expect-error: derleme betiği, tür dosyası yok
import { languages, problems, texts } from '../scripts/dil/dil.mjs';
import { format, known, LANGS } from '../src/lib/i18n';

const keys = (code: string, id = 'a.svelte'): string[] => scan(code, id).items.map((i: { key: string }) => i.key);

describe('metin ayıklama', () => {
  it('yazıyı içindeki değerle tek metin yapar, boşluğu yerinde bırakır', () => {
    const src = '<p>\n  En çok {max} uygulama <b>Ekle</b>\n</p>';
    expect(keys(src)).toEqual(['En çok {0} uygulama', 'Ekle']);
    expect(rewrite(src, 'a.svelte', new Set(['En çok {0} uygulama'])).code).toContain('<p>\n  {__t("En çok {0} uygulama", max)} <b>Ekle</b>\n</p>');
  });
  it('şablon, öznitelik ve iç içe metni çevirir; kimlik, tür ve olay adına dokunmaz', () => {
    const src = "type A = 'Açık';\nexport const f = (n: number) => call('Komut', { id: 'mail', text: `${n} iş ${n > 1 ? 'Bitti' : 'x'}` });";
    expect(keys(src, 'a.ts')).toEqual(['{0} iş {1}', 'Bitti']);
    expect(rewrite(src, 'a.ts', new Set(['{0} iş {1}', 'Bitti'])).code).toContain("text: __t(\"{0} iş {1}\", n, n > 1 ? __t(\"Bitti\") : 'x')");
    expect(keys('<i class="Ana" title="Ses %{v}"></i>')).toEqual(['Ses %{0}']);
  });
  it('dosyaya özel çeviri genelden önce gelir', () => {
    expect(rewrite('<p>Kapat</p>', 'src/dock/Power.svelte', new Set(['Kapat', 'Kapat@@Power'])).code).toContain('__t("Kapat@@Power")');
  });
  it('metin.json kimliğe benzeyen kısa sözü yalnız yazıldığı dosyada alır', () => {
    expect(keys("export const f = (n: number) => `${n} oturum`;", 'a.ts')).toEqual(['{0} oturum']);
    const src = "export const f = () => 'bitti';";
    expect(keys(src, 'src/lib/sources.ts')).toEqual(['bitti']);
    expect(keys(src, 'src/lib/dots.ts')).toEqual([]);
  });
  it('tarih ve harf biçimi seçili dile uyar', () => {
    expect(rewrite("export const d = (x: Date) => x.toLocaleDateString('tr-TR');", 'a.ts', new Set()).code).toContain('toLocaleDateString(__locale)');
  });
});

describe('çeviri', () => {
  it('değerleri yerleştirir ve çoğulu dile göre seçer', () => {
    expect(format('{1} of {0}', [3, 'a'])).toBe('a of 3');
    const en = new Intl.PluralRules('en');
    expect([1, 2].map(n => format('{0} file|{0} files', [n], en))).toEqual(['1 file', '2 files']);
    const pl = new Intl.PluralRules('pl');
    expect([1, 3, 5].map(n => format('{0} plik|{0} pliki|{0} plików', [n], pl))).toEqual(['1 plik', '3 pliki', '5 plików']);
  });
  it('bilinmeyen dil Türkçe olur; diller Rust listesiyle aynı', () => {
    expect(known('xx')).toBe('tr');
    const rust = readFileSync('src-tauri/src/lang.rs', 'utf8').split('static NOW')[0]!;
    expect(LANGS.map(l => l.id)).toEqual([...rust.matchAll(/\("(\w+)", 0x/g)].map(m => m[1]));
  });
  it('sözlüklerde bozuk yer tutucu ve kaynağı kalmamış satır yok', () => {
    const live = texts();
    expect(languages().flatMap((l: string) => problems(l, live))).toEqual([]);
  }, 60_000);
});
