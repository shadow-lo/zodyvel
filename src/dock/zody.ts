// Dock'un Zody modülü (D7): kapsülün solunda Zody yüzü. Ada özeti üretir
// (src/island/shell/dock-link.svelte.ts), Rust saklar ve dock'lara yayar (`dock://zody`); dock yalnız çizer.
// Saf, testli (tests/dock-zody.test.ts). Hareket yok. `dots` çizilmez; yazı ve açıklama için.
import { byUrgency } from '../lib/agent-view';
import type { AgentSession, AgentStatus } from '../lib/types';

/** Özette en çok bu kadar oturum durumu. */
export const ZODY_DOTS = 4;

export type ZodyState = 'idle' | 'working' | 'approval' | 'done' | 'error';

export interface DockZody {
  /** En acil solda, en çok `ZODY_DOTS`. */
  dots: AgentStatus[];
  /** Oturum sayısı (noktalardan fazla olabilir). */
  sessions: number;
  approvals: number;
  music: boolean;
  state: ZodyState;
  /** Bugünkü sıradaki saatli plan ("15:00 Toplantı"), yoksa null. Yalnız Çubuk görünümünün yazısında. */
  next: string | null;
}

export const EMPTY_ZODY: DockZody = { dots: [], sessions: 0, approvals: 0, music: false, state: 'idle', next: null };

/** Plan yazısı en çok bu kadar karakter. */
export const NEXT_MAX = 28;

export function dockZody(
  agents: readonly Pick<AgentSession, 'status' | 'lastSeen'>[],
  approvals: number,
  music: boolean,
  next: { time: string; title: string } | null = null,
): DockZody {
  const sorted = byUrgency([...agents]);
  const has = (s: AgentStatus) => agents.some(a => a.status === s);
  const state: ZodyState =
    approvals > 0 || has('waiting_approval') ? 'approval' : has('error') ? 'error' : has('running') ? 'working' : has('done') ? 'done' : 'idle';
  const plan = next ? `${next.time} ${next.title}`.trim() : '';
  return {
    dots: sorted.slice(0, ZODY_DOTS).map(a => a.status),
    sessions: agents.length,
    approvals,
    music,
    state,
    next: plan ? (plan.length > NEXT_MAX ? `${plan.slice(0, NEXT_MAX - 1)}…` : plan) : null,
  };
}

/** Değişti mi (dock'a yalnız değişiklik gönderilir). */
export const zodyKey = (z: DockZody) => `${z.state}|${z.dots.join(',')}|${z.sessions}|${z.approvals}|${z.music ? 1 : 0}|${z.next ?? ''}`;

/** Selam (boşken): saate göre. */
export function greeting(hour: number): string {
  if (hour >= 5 && hour < 12) return 'Günaydın';
  if (hour >= 12 && hour < 18) return 'İyi günler';
  if (hour >= 18 && hour < 23) return 'İyi akşamlar';
  return 'İyi geceler';
}

/** Çubuk görünümünde "Zody" altındaki kısa durum satırı (öncelik: onay, hata, çalışan, sıradaki plan, bitti, müzik, selam). */
export function zodyLine(z: DockZody, hour: number): string {
  if (z.state === 'approval') return z.approvals > 1 ? `${z.approvals} onay bekliyor` : 'Onay bekliyor';
  if (z.state === 'error') return 'Bir işte hata var';
  const running = z.dots.filter(d => d === 'running').length;
  if (running > 0) return `${running} iş çalışıyor`;
  if (z.next) return `Sıradaki: ${z.next}`;
  if (z.state === 'done') return 'İş bitti';
  if (z.music) return 'Müzik çalıyor';
  return greeting(hour);
}

/** Fare üstündeki açıklama. */
export function zodyTitle(z: DockZody): string {
  const parts = ['Zody'];
  if (z.approvals > 0) parts.push(`${z.approvals} onay bekliyor`);
  const running = z.dots.filter(d => d === 'running').length;
  if (z.state === 'error') parts.push('bir oturumda hata');
  if (running > 0) parts.push(`${running} oturum çalışıyor`);
  else if (z.sessions > 0 && z.approvals === 0 && z.state !== 'error') parts.push(`${z.sessions} oturum`);
  if (z.music) parts.push('müzik çalıyor');
  if (parts.length === 1) parts.push('adayı aç');
  return parts.join(' · ');
}
