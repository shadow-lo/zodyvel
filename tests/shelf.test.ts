import { describe, expect, it } from 'vitest';
import { dropText, folderLabel, kindLabel, outside, pastThreshold, sendChip, sentText, sessionSub, shelfVisible } from '../src/lib/shelf';
import { defaultFeatures, defaultSettings } from '../src/lib/types';

describe('dosya rafı', () => {
  it('varsayılan açık; eski ayar dosyasında da', () => {
    expect(defaultFeatures().shelf).toBe(true);
    expect(defaultSettings.features.shelf).toBe(true);
  });

  it('kapalıyken bölüm hiç görünmez (rafta dosya olsa da, sürükleme olsa da)', () => {
    expect(shelfVisible(false, 3, false)).toBe(false);
    expect(shelfVisible(false, 0, true)).toBe(false);
    expect(shelfVisible(true, 0, false)).toBe(false);
    expect(shelfVisible(true, 0, true)).toBe(true);
    expect(shelfVisible(true, 2, false)).toBe(true);
  });

  it('etiketler', () => {
    expect(kindLabel({ name: 'rapor.final.pdf', dir: false })).toBe('PDF');
    expect(kindLabel({ name: 'Proje', dir: true })).toBe('Klasör');
    expect(kindLabel({ name: 'Makefile', dir: false })).toBe('Dosya');
    expect(kindLabel({ name: '.env', dir: false })).toBe('Dosya');
    expect(folderLabel('C:\\Users\\a\\Belgeler\\x.pdf')).toBe('…\\a\\Belgeler');
    expect(folderLabel('D:\\x.pdf')).toBe('D:');
    expect(dropText(2)).toBe('2 dosya rafa eklendi');
    expect(dropText(0)).toBe('Zaten rafta');
  });

  it('tıklama sürükleme sayılmaz', () => {
    expect(pastThreshold(2, 2)).toBe(false);
    expect(pastThreshold(3, 3)).toBe(true);
  });
});

describe('raf → AI (K5)', () => {
  it('satır alt yazısı: Zodyvel görevi, masaüstü, VS Code, araç', () => {
    expect(sessionSub({ tool: 'claude', taskNo: 2, app: null, attach: true })).toBe('Zodyvel görevi #2');
    expect(sessionSub({ tool: 'claude', taskNo: 2, app: null, attach: false })).toBe('Claude Code');
    expect(sessionSub({ tool: 'claude', app: 'Claude.exe' })).toBe('Claude masaüstü');
    expect(sessionSub({ tool: 'codex', app: 'Code.exe' })).toBe('Codex · VS Code');
    expect(sessionSub({ tool: 'claude', app: 'WindowsTerminal.exe' })).toBe('Claude Code');
  });

  it('çip ne olacağını söyler, imleç üstündeyken bırak der', () => {
    expect(sendChip(true, false)).toBe('dosya eklenir');
    expect(sendChip(false, false)).toBe('yolu kopyala');
    expect(sendChip(true, true)).toBe('Bırak → eklenir');
    expect(sendChip(false, true)).toBe('Bırak → kopyala');
  });

  it('gönderim notu', () => {
    const base = { how: 'attached' as const, focused: false, count: 1, name: 'rapor.pdf' };
    expect(sentText(base, 'Demo')).toBe('rapor.pdf → Demo · göreve eklendi');
    expect(sentText({ ...base, how: 'copied', focused: true, count: 3 }, 'api')).toBe('3 dosya → api · yol kopyalandı, pencere öne geldi');
    expect(sentText({ ...base, how: 'copied' }, 'api')).toBe('rapor.pdf → api · yol kopyalandı');
    expect(sentText({ ...base, error: 'Bu oturum artık yok.' }, 'api')).toBe('api: Bu oturum artık yok.');
  });

  it('kart adadan çıkınca Windows sürüklemesine geçer', () => {
    const r = { left: 10, top: 10, right: 110, bottom: 60 };
    expect(outside(50, 30, r)).toBe(false);
    expect(outside(114, 30, r)).toBe(false);
    expect(outside(120, 30, r)).toBe(true);
    expect(outside(50, 0, r)).toBe(true);
  });
});

import { sizeText, upsertXfer, xferActive, xferPercent, xferText } from '../src/lib/shelf';
import type { PhoneXfer } from '../src/lib/types';

const xfer = (over: Partial<PhoneXfer> = {}): PhoneXfer => ({ id: 'a', device: 'd', dir: 'in', name: 'x.jpg', size: 4_800_000, done: 0, state: 'running', sha: '', ...over });

describe('telefon dosya aktarımı (G8a)', () => {
  it('boyut ve yüzde', () => {
    expect(sizeText(512)).toBe('512 B');
    expect(sizeText(1536)).toBe('1,5 KB');
    expect(sizeText(4_800_000)).toBe('4,6 MB');
    expect(sizeText(200 * 1024 * 1024)).toBe('200 MB');
    expect(xferPercent(xfer({ done: 2_400_000 }))).toBe(50);
    expect(xferPercent(xfer({ size: 0 }))).toBe(0);
    expect(xferPercent(xfer({ done: 99_999_999 }))).toBe(100);
  });

  it('durum metinleri', () => {
    expect(xferText(xfer({ done: 2_400_000 }))).toContain('telefondan geliyor %50');
    expect(xferText(xfer({ dir: 'out', done: 0 }))).toContain('telefona gidiyor %0');
    expect(xferText(xfer({ state: 'offered', dir: 'out' }))).toContain('telefonda onay bekleniyor');
    expect(xferText(xfer({ state: 'done' }))).toContain('Telefondan geldi');
    expect(xferText(xfer({ state: 'failed', why: 'ext' }))).toBe('Engellendi: çalıştırılabilir dosya engellendi');
    expect(xferText(xfer({ state: 'failed', why: 'hash', dir: 'out' }))).toBe('Başarısız: doğrulama tutmadı');
    expect(xferText(xfer({ state: 'cancelled' }))).toContain('yarım dosya silindi');
  });

  it('süren aktarımlar iptal edilebilir, biten edilemez', () => {
    expect(xferActive(xfer())).toBe(true);
    expect(xferActive(xfer({ state: 'offered' }))).toBe(true);
    expect(xferActive(xfer({ state: 'done' }))).toBe(false);
  });

  it('liste: aynı kimlik güncellenir, en çok 6 satır, süren satır düşmez', () => {
    let list: PhoneXfer[] = [];
    list = upsertXfer(list, xfer({ id: '1', done: 1 }));
    list = upsertXfer(list, xfer({ id: '1', done: 2 }));
    expect(list).toHaveLength(1);
    expect(list[0]?.done).toBe(2);
    for (let i = 2; i < 12; i++) list = upsertXfer(list, xfer({ id: String(i), state: 'done' }));
    expect(list).toHaveLength(6);
    expect(list.some(x => x.id === '1')).toBe(true);
  });

  it('varsayılan ayar 200 MB', () => {
    expect(defaultSettings.phoneFiles?.maxMb).toBe(200);
  });
});
