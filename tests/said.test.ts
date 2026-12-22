import { describe, expect, it } from 'vitest';
import { saidLine } from '../src/lib/said';

describe('ajanın son sözünden tek cümle', () => {
  it.each([
    ['**3 dosya güncellendi.**\n\n- `README.md`: kurulum', '3 dosya güncellendi'],
    ['**Bitti.** Testler geçti ve sürüm hazır.', 'Testler geçti ve sürüm hazır'],
    ['Tamam!\n\n## Giriş hatası düzeldi, 12 test geçti', 'Giriş hatası düzeldi, 12 test geçti'],
    ['Yaptıklarım şunlar:\n1. `user_id` alanı eklendi', 'user_id alanı eklendi'],
    ['Derleme durdu: auth.ts, 42. satır eksik. Bakar mısın?', 'Derleme durdu: auth.ts, 42. satır eksik'],
    ['```ts\nconst a = 1;\n```\n[Belgeye](https://x.y) bir bölüm eklendi', 'Belgeye bir bölüm eklendi'],
    ['Bitti.', 'Bitti'],
    ['---\n| a | b |', ''],
    ['', ''],
  ])('%j', (reply, line) => expect(saidLine(reply)).toBe(line));

  it('uzun cümle sözcük sonunda kısalır; yoksa boş', () => {
    const line = saidLine('sözcük '.repeat(40));
    expect(line.length).toBeLessThanOrEqual(90);
    expect(line.endsWith('sözcük…')).toBe(true);
    expect(saidLine(null)).toBe('');
  });
});
