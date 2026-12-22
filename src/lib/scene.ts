// Tek sahne mini ada (sade tasarım B, Faz 2; design/sade-B-v2.html "Mini ada"). Bir anda tek sahne gösterilir,
// öncelik: onay › uzaktan › çalışan › bitti › müzik › saat. Geri kalanlar altta renksiz tek satırda (dock).
// Saf fonksiyonlar: ada her değişimde yeniden hesaplar, zamanlayıcı yok.
import type { AgentStatus } from './types';

export type SceneKind = 'approval' | 'remote' | 'working' | 'done' | 'music' | 'clock';

/** Bitti sahnesi bu kadar süre öne çıkar; sonra müzik/saat sahnesine döner. */
export const DONE_FRESH_MS = 10 * 60_000;
/** Alt satırda en çok bu kadar öğe. */
export const DOCK_MAX = 4;

export interface SceneAgent {
  id: string;
  status: AgentStatus;
  statusSince: number;
  missed?: boolean;
}

export interface SceneInput {
  /** Bekleyen (katlanmamış) onay/soru sayısı. */
  approvals: number;
  /** Uzaktan Kontrol görevi sürüyor (çalışıyor ya da duraklatıldı; bitti değil). */
  remote: boolean;
  agents: SceneAgent[];
  /** Kullanıcının seçtiği oturum (varsa sahnede o durur). */
  selected: string | null;
  music: { playing: boolean; title: string } | null;
  /** Okunmamış mail / bekleyen GitHub; kaynak kapalıysa 0. */
  mail: number;
  github: number;
  now: number;
}

export interface Scene {
  kind: SceneKind;
  /** Çalışan/bitti sahnesinde gösterilen oturum. */
  lead: string | null;
  /** Bitti sahnesi hata ile bitti. */
  failed: boolean;
}

const BUSY: ReadonlySet<AgentStatus> = new Set(['running', 'waiting_input', 'waiting_approval']);

export const isBusy = (status: AgentStatus) => BUSY.has(status);

function prefer<T extends SceneAgent>(list: T[], selected: string | null): T | undefined {
  return list.find(a => a.id === selected) ?? list[0];
}

export function pickScene(i: SceneInput): Scene {
  if (i.approvals > 0) return { kind: 'approval', lead: null, failed: false };
  if (i.remote) return { kind: 'remote', lead: null, failed: false };
  const busy = i.agents.filter(a => isBusy(a.status));
  if (busy.length) {
    // Çalışan, kullanıcı girdisi bekleyenden önce gelir (seçili oturum yine önde).
    const running = busy.filter(a => a.status === 'running');
    const lead = busy.find(a => a.id === i.selected) ?? prefer(running.length ? running : busy, null)!;
    return { kind: 'working', lead: lead.id, failed: false };
  }
  const fresh = i.agents
    .filter(a => (a.status === 'done' || a.status === 'error') && i.now - a.statusSince < DONE_FRESH_MS)
    .sort((a, b) => b.statusSince - a.statusSince);
  if (fresh.length) {
    const lead = prefer(fresh, i.selected)!;
    return { kind: 'done', lead: lead.id, failed: lead.status === 'error' };
  }
  if (i.music?.playing) return { kind: 'music', lead: null, failed: false };
  return { kind: 'clock', lead: null, failed: false };
}

export type DockId = 'ai' | 'music' | 'mail' | 'github';
export interface DockItem {
  id: DockId;
  label: string;
  value: string;
  /** G1: sahnede olmayan bir oturumun onay süresi doldu, araçta bekliyor (turuncu nokta). */
  missed?: boolean;
}

/** Sahnede olmayanların renksiz özeti. */
export function dockItems(i: SceneInput, scene: Scene): DockItem[] {
  const out: DockItem[] = [];
  const busy = i.agents.filter(a => isBusy(a.status)).length;
  if (scene.lead) {
    const rest = i.agents.length - 1;
    const missed = i.agents.some(a => a.missed && a.id !== scene.lead);
    if (rest > 0) out.push({ id: 'ai', label: 'AI', value: `+${rest} oturum`, ...(missed ? { missed } : {}) });
  } else if (i.agents.length) {
    const missed = i.agents.some(a => a.missed);
    out.push({ id: 'ai', label: 'AI', value: busy ? `${busy} çalışıyor` : `${i.agents.length} oturum`, ...(missed ? { missed } : {}) });
  }
  if (scene.kind !== 'music' && i.music) out.push({ id: 'music', label: 'Müzik', value: i.music.title });
  if (i.mail > 0) out.push({ id: 'mail', label: 'Mail', value: String(i.mail) });
  if (i.github > 0) out.push({ id: 'github', label: 'GitHub', value: String(i.github) });
  return out.slice(0, DOCK_MAX);
}

/** Sahnenin renk alanı (ColorField durumu); saatte alan yok. */
export function sceneField(scene: Scene): 'approval' | 'remote' | 'working' | 'done' | 'error' | 'music' | null {
  if (scene.kind === 'clock') return null;
  if (scene.kind === 'done' && scene.failed) return 'error';
  return scene.kind;
}
