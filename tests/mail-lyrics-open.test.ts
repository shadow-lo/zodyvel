// Mail sekmesi açılınca otomatik yenileme (tüm temalar, 30 sn sınırı) ve Sekmeler'de müzik açılış sekmesi
// (sözü varsa Sözler, yoksa Kontroller).
import { readFileSync } from 'node:fs';
import { beforeEach, describe, expect, it, vi } from 'vitest';

const calls: { cmd: string; args?: Record<string, unknown> }[] = [];
let reply: unknown = null;
vi.mock('../src/lib/ipc', () => ({
  inTauri: true,
  call: vi.fn(async (cmd: string, args?: Record<string, unknown>) => {
    calls.push({ cmd, args });
    return undefined;
  }),
  callOrThrow: vi.fn(async (cmd: string, args?: Record<string, unknown>) => {
    calls.push({ cmd, args });
    return reply;
  }),
  on: vi.fn(async () => () => {}),
}));

const { hub, mailOpened, MAIL_AUTO_MS } = await import('../src/lib/sources.svelte');
const { idleState } = await import('../src/lib/sources');
const { ensureLyrics, hasLyrics, dropLyrics } = await import('../src/lib/lyrics-store.svelte');

const song = { title: 'Gece', artist: 'Örnek', durationMs: 200_000 } as never;

beforeEach(() => {
  calls.length = 0;
});

describe('Mail sekmesi otomatik yenileme', () => {
  it('bağlı değilken hiç istek yok; bağlıyken yeniler, 30 sn içinde tekrar etmez', () => {
    hub.list = [idleState('mail', 'off')];
    expect(mailOpened(1_000_000)).toBe(false);
    expect(calls).toEqual([]);
    hub.list = [idleState('mail', 'ok')];
    expect(mailOpened(1_000_000)).toBe(true);
    expect(calls).toEqual([{ cmd: 'source_refresh', args: { id: 'mail' } }]);
    expect(mailOpened(1_000_000 + MAIL_AUTO_MS - 1)).toBe(false);
    expect(mailOpened(1_000_000 + MAIL_AUTO_MS)).toBe(true);
    hub.paused = true;
    expect(mailOpened(9_000_000), 'kaynaklar duraklatılmışken yenilemez').toBe(false);
    hub.paused = false;
  });

  it('kabuk yalnız açık adada ve Mail sekmesindeyken çağırır', () => {
    const shell = readFileSync('src/island/shell/shell.svelte.ts', 'utf8');
    expect(shell).toContain("if (this.island.level > 0 && this.tab === 'mail' && !this.island.write && !this.island.search && !this.island.profiles) untrack(() => mailOpened());");
  });
});

describe('Sekmeler müzik açılış sekmesi', () => {
  it('sözü olan şarkıda true; enstrümantal, bulunamadı ya da yüklenmemişken false', async () => {
    dropLyrics();
    expect(hasLyrics(song)).toBe(false);
    reply = { kind: 'synced', lines: [{ atMs: 0, text: 'la' }], plain: '' };
    ensureLyrics(song);
    expect(hasLyrics(song), 'yanıt gelmeden Kontroller').toBe(false);
    await vi.waitFor(() => expect(hasLyrics(song)).toBe(true));
    ensureLyrics(song);
    expect(calls.filter(c => c.cmd === 'music_lyrics')).toHaveLength(1);
    reply = { kind: 'instrumental', lines: [], plain: '' };
    ensureLyrics({ ...(song as object), title: 'Video' } as never);
    await vi.waitFor(() => expect(calls.filter(c => c.cmd === 'music_lyrics')).toHaveLength(2));
    await Promise.resolve();
    expect(hasLyrics({ ...(song as object), title: 'Video' } as never)).toBe(false);
    expect(hasLyrics(song), 'başka şarkının sözü sayılmaz').toBe(false);
  });

  it('Müzik ekranı Kontroller ile açılır, sözler kontrollerle birlikte görünür', () => {
    const view = readFileSync('src/island/views/DetailMusic.svelte', 'utf8');
    expect(view).toContain("let pane = $state<'controls' | 'lyrics'>('controls');");
    expect(view).toContain('lyrics={showLyr ? lyr : undefined}');
    expect(view).toContain("onclick={() => pick('lyrics')}");
  });
});
