// Ses S2: sesle gelen söz → Zody sohbeti → kart, uçtan uca (Tauri köprüsü taklit). Ses hiçbir şeyi onaylamaz,
// iş başlatmaz; eylem istekleri `source: voice` ile gider (Rust okuma dışında kart ister), iş kartı duyulan sözü
// taşır ve Başlat'a basılınca `via: voice` ile (yalnız Yaz) gider.
import { beforeEach, describe, expect, it, vi } from 'vitest';

const calls: { cmd: string; args?: Record<string, unknown> }[] = [];

vi.mock('../src/lib/ipc', () => ({
  inTauri: true,
  call: vi.fn(async (cmd: string, args?: Record<string, unknown>) => {
    calls.push({ cmd, args });
    return cmd === 'actions_pending' || cmd === 'jobs_saved_list' ? [] : undefined;
  }),
  callOrThrow: vi.fn(async (cmd: string, args?: Record<string, unknown>) => {
    calls.push({ cmd, args });
    if (cmd === 'actions_request') {
      const a = args as { action: string; source: string };
      // Rust `ses_karti`: sesle gelen okuma dışı istek her zaman bekler.
      return a.source === 'voice'
        ? { status: 'pending', request: { id: 41, action: a.action, risk: 'safe', summary: a.action, source: a.source, createdMs: 0 } }
        : { status: 'done', result: null };
    }
    if (cmd === 'jobs_start') return 7;
    if (cmd === 'brain_ask') return 'Tamam.';
    throw new Error(`beklenmeyen komut ${cmd}`);
  }),
  callRaw: vi.fn(),
  on: vi.fn(() => () => {}),
}));

const { chat, clearChat, decideJob, say } = await import('../src/lib/chat.svelte');

beforeEach(() => {
  calls.length = 0;
  clearChat();
});

const last = () => chat.messages[chat.messages.length - 1]!;

describe('sesle gelen iş cümlesi (S2)', () => {
  it('"ilk 3 forku analiz et" → bekleyen başlatma kartı, iş kendiliğinden başlamaz', async () => {
    await say('İlk 3 forku analiz et ve bana özet çıkar.', 'voice');
    expect(chat.messages[0]).toMatchObject({ from: 'me', via: 'voice' });
    const m = last();
    expect(m.text).toMatch(/^Şunu anladım: Fork analizi/);
    expect(m.job).toMatchObject({ state: 'waiting', via: 'voice', plan: { template: 'forks', ask: 'İlk 3 forku analiz et ve bana özet çıkar.' } });
    expect(calls.some(c => c.cmd === 'jobs_start')).toBe(false);
  });

  it('Başlat (fare) işi via: voice ve Yaz seviyesiyle gönderir', async () => {
    await say('İlk 3 forku analiz et', 'voice');
    const m = last();
    await decideJob(m.id, m.job!.plan, { model: 'sonnet', effort: 'medium', repo: 'shadow-lo/Zodyvels' });
    const start = calls.find(c => c.cmd === 'jobs_start')!;
    expect(start.args?.req).toMatchObject({ via: 'voice', level: 'yaz', folder: null, parent: null });
    expect(chat.messages.find(x => x.id === m.id)?.job?.state).toBe('started');
  });

  it('yazıyla gelen iş kartı via taşımaz', async () => {
    await say('İlk 3 forku analiz et');
    const m = last();
    expect(m.job?.via).toBeUndefined();
    await decideJob(m.id, m.job!.plan, { model: 'sonnet', effort: 'medium', repo: 'a/b' });
    expect(calls.find(c => c.cmd === 'jobs_start')?.args?.req).not.toHaveProperty('via');
  });
});

describe('ses onay vermez', () => {
  it('"onayla" / "evet onayla" hiçbir kartı onaylamaz', async () => {
    for (const t of ['Onayla', 'Evet, onayla']) {
      await say(t, 'voice');
      expect(calls.some(c => c.cmd === 'actions_decide')).toBe(false);
    }
  });

  it('sesle gelen eylem isteği source: voice ile gider ve kart olarak bekler', async () => {
    await say("Yarın 10'da toplantı ekle", 'voice');
    const req = calls.find(c => c.cmd === 'actions_request');
    expect(req?.args).toMatchObject({ action: 'today.event_add', source: 'voice' });
    expect(last().card).toMatchObject({ id: 41, state: 'waiting' });
    expect(calls.some(c => c.cmd === 'actions_decide')).toBe(false);
  });

  it('model beynine via: voice gider', async () => {
    const { data } = await import('../src/lib/store.svelte');
    data.settings.modules.brain = true;
    await say('Bana kısa bir şiir yaz', 'voice');
    expect(calls.find(c => c.cmd === 'brain_ask')?.args).toMatchObject({ via: 'voice' });
  });
});
