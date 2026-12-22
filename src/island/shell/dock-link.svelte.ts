// Ada → dock köprüsü (D7): adanın durum özeti (oturum noktaları, onay, müzik) değişince Rust'a gider; Rust saklar
// ve dock'lara yayar. Yalnız görünen bir şey değişince tek çağrı; zamanlayıcı yok. Dock kapalıyken de zararsız
// (Rust yalnız saklar).
import { call } from '../../lib/ipc';
import { dockZody, zodyKey } from '../../dock/zody';
import type { AgentSession } from '../../lib/types';

type Next = { time: string; title: string } | null;

export function linkDock(read: () => { agents: readonly AgentSession[]; approvals: number; music: boolean; next: Next }) {
  let last = '';
  $effect(() => {
    const { agents, approvals, music, next } = read();
    const z = dockZody(agents, approvals, music, next);
    const key = zodyKey(z);
    if (key === last) return;
    last = key;
    void call('dock_zody_set', { state: z });
  });
}
