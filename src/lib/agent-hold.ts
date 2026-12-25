// Doğru durum (design/dogru-durum.html, seçilen 1A + 2B): ajan yanıtladıktan sonra arkada süren işler ve otomatik modun
// engellediği işlemler. Saf fonksiyonlar; veri Rust'tan gelir (agents/state.rs `background`, `holding`, `denied`).
// Metinler güvenilmeyen içeriktir: yalnız düz yazı olarak çizilir.
import { HIDDEN, reveal } from './approval';
import type { AgentSession, BackgroundTask, DeniedAction } from './types';

type Jobs = Pick<AgentSession, 'background'>;

/** Bitmesi beklenen işler ("Bitti" bunlar bitince gelir). */
export const holdJobs = (a: Jobs): BackgroundTask[] => (a.background ?? []).filter(b => !b.open);
/** Kendiliğinden bitmeyen işler (geliştirme sunucusu, izleme). */
export const openJobs = (a: Jobs): BackgroundTask[] => (a.background ?? []).filter(b => b.open);
/** "1 iş açık"; yoksa boş. */
export const openText = (n: number): string => (n > 0 ? `${n} iş açık` : '');

const KIND: Record<string, string> = { shell: 'komut', subagent: 'alt ajan', workflow: 'iş akışı' };
export const jobKind = (b: Pick<BackgroundTask, 'kind'>): string => KIND[b.kind] ?? 'iş';
export const jobName = (b: Pick<BackgroundTask, 'name'>): string => b.name.trim() || 'Adsız iş';

/** Kapalı adada yazan ad: tek işte adı, çoğunda "2 iş". */
export function holdName(a: Jobs): string {
  const jobs = holdJobs(a);
  return jobs.length === 1 ? jobName(jobs[0]!) : `${jobs.length || 1} iş`;
}

/** Karar bekleyen engellenmiş işlemler (yeniden denenmesi istenenler hariç). */
export const deniedLeft = (a: Pick<AgentSession, 'denied'>): DeniedAction[] => (a.denied ?? []).filter(d => !d.sent);
export const deniedText = (n: number): string => `${n} işlem engellendi`;

/** Kapalı adada işareti görünecek oturum: görülmemiş engeli olanların en yenisi. Örnek oturumlar sayılmaz. */
export function deniedAgent<T extends Pick<AgentSession, 'denied' | 'demo'>>(agents: readonly T[], seen: ReadonlySet<number>): T | null {
  let best: { a: T; at: number } | null = null;
  for (const a of agents) {
    if (a.demo) continue;
    const at = Math.max(...deniedLeft(a).filter(d => !seen.has(d.id)).map(d => d.at));
    if (Number.isFinite(at) && (!best || at > best.at)) best = { a, at };
  }
  return best?.a ?? null;
}

/** Oturuma "yeniden dene" iletilebiliyor mu: çalışana not, boştakine (arka planı bekleyen dahil) görev. */
export const reachable = (a: Pick<AgentSession, 'status' | 'canNote' | 'canTask' | 'holding'>): boolean =>
  a.status === 'running' || a.status === 'waiting_approval' ? a.canNote || Boolean(a.holding && a.canTask) : a.canTask;

/** Satırdaki düğme. `inspect`: komutun tamamı görünmüyor, önce ayrıntıda okunur. null: yeniden denemenin yolu yok. */
export type DeniedAct = 'retry' | 'inspect' | 'sent' | null;
export function deniedAct(d: DeniedAction, can: boolean, fits: boolean): DeniedAct {
  if (d.sent) return 'sent';
  if (!fits || d.more || d.clipped || [d.action, d.detail].some(t => HIDDEN.test(t) || t.includes('…'))) return 'inspect';
  return can && d.retry ? 'retry' : null;
}

/** Ayrıntıda gösterilen metin; gizli karakterler görünür yazılır. `whole`: aracın sorduğunun tamamı bu. */
export function deniedBody(d: DeniedAction): { text: string; whole: boolean } {
  return { text: reveal(d.full ?? d.detail).trimEnd(), whole: !d.clipped && (!d.more || d.full !== null) };
}
