// @vitest-environment ada
// Dosyalar sekmesi: kapanış yarıda kalsa da yeni açılışta liste yeniden istenir (eski kimlikler Rust'ta silinmiştir).
import { beforeEach, describe, expect, it, vi } from 'vitest';

const bus = vi.hoisted(() => ({ asked: [] as ((list: unknown) => void)[] }));
vi.mock('../src/lib/ipc', () => {
  const call = (cmd: string) => new Promise(done => cmd === 'start_files' && bus.asked.push(done));
  return { inTauri: true, call, callOrThrow: call, callRaw: call, on: () => () => {} };
});

import { dropFiles, needFiles, release, sd } from '../src/start/data.svelte';

const list = (id: string) => [{ id, name: 'deneme.txt', place: 'Belgeler', at: 1 }];

describe('Dosyalar listesi', () => {
  beforeEach(() => {
    release([]);
    bus.asked.length = 0;
  });

  it('bir açılışta bir kez istenir, yeni açılışta yeniden', async () => {
    const first = needFiles();
    void needFiles();
    expect(bus.asked).toHaveLength(1);
    bus.asked[0]!(list('eski'));
    await first;
    await needFiles();
    expect(bus.asked).toHaveLength(1);

    dropFiles();
    expect(sd.files).toBeNull();
    const next = needFiles();
    expect(bus.asked).toHaveLength(2);
    bus.asked[1]!(list('yeni'));
    await next;
    expect(sd.files?.[0]?.id).toBe('yeni');
  });

  it('eski açılıştan geç gelen liste yenisini ezmez', async () => {
    const late = needFiles();
    dropFiles();
    const next = needFiles();
    bus.asked[1]!(list('yeni'));
    await next;
    bus.asked[0]!(list('eski'));
    await late;
    expect(sd.files?.[0]?.id).toBe('yeni');
  });
});
