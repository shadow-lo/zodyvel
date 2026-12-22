// Zody'nin işleri (J1): Rust `jobs` modülünün tipleri ve İşlerim şeridi/Defter yardımcıları.
// Veri Rust'ta şifreli Defter'de; arayüz yalnız durum değişince ("jobs-changed") yeniler, yoklama yok.

import type { JobChip } from './glance';
import { pick } from './tone';
import { call } from './ipc';

export type JobLevel = 'yaz' | 'oku' | 'calis';
export type JobModel = 'sonnet' | 'opus';
export type JobEffort = 'low' | 'medium' | 'high';
export type JobState = 'queued' | 'running' | 'done' | 'failed' | 'stopped' | 'interrupted' | 'waiting';
/** Sürüyor sayılan durumlar (Durdur düğmesi; silinemez). */
export const ACTIVE: readonly JobState[] = ['queued', 'running', 'waiting'];

export interface JobMeta {
  id: number;
  title: string;
  level: JobLevel;
  model: JobModel;
  effort: JobEffort;
  state: JobState;
  created: number;
  started?: number | null;
  ended?: number | null;
  folderName?: string | null;
  parent?: number | null;
  pinned: boolean;
  archived: boolean;
  seen: boolean;
  turns: number;
  error?: string | null;
  /** İşe eklenen dış veri (J3), ör. "GitHub · sahip/ad forkları". */
  source?: string | null;
  /** J4: sonuçta dikkat isteyen bir şey var (ör. şüpheli fork). */
  warn?: boolean;
  /** J4: tek cümlelik sonuç. */
  note?: string | null;
  /** J6: sonuçtaki "Sıradaki adım". */
  next?: string | null;
  /** J7: istenen hesap (0 otomatik). */
  account?: number;
  /** J7: limit koruması açık (zamanlı ya da "limit açılınca" iş). */
  guard?: boolean;
  /** J7: limit bekleyişinin sonu (ms). */
  waitUntil?: number | null;
  /** J7: başlatan kayıtlı iş. */
  saved?: number | null;
  /** S2: iş cümlesi sesle geldi (Başlat'a yine fareyle basıldı). */
  voice?: boolean;
}

export interface JobDetail {
  prompt: string;
  folder?: string | null;
  result: string;
  github?: GithubFeed | null;
  /** J4: fork analizinin yapılandırılmış sonucu. */
  forks?: ForkReport | null;
  /** J5: forkları ayrı dalda hazırlama planı ve sonucu. */
  merge?: MergePlan | null;
  mergeOut?: MergeOut | null;
}

/** J5: Rust `jobs::merge` tipleri. */
export interface MergePlan {
  source: number;
  base: string;
  baseBranch: string;
  forks: { name: string; branch: string; risk: ForkRisk }[];
  folder: string;
  branch: string;
}
export type MergeStage = 'ready' | 'applied' | 'pushed' | 'dropped';
export interface MergeOut {
  stage: MergeStage;
  merged: string[];
  skipped: { name: string; why: string }[];
  byAi: string[];
  commits: string[];
  stat: string;
  baseCommit: string;
}
/** J5: Defter'den adaya giden "forkları projeye ekle" onay isteği (Rust `MergeAsk`). */
export interface MergeAsk {
  source: number;
  base: string;
  folder: string;
  folderName: string;
  forks: { name: string; risk: ForkRisk; importance: ForkImportance }[];
}

/** J4: Rust `jobs::forks` tipleri. */
export type ForkRisk = 'temiz' | 'supheli' | 'tehlikeli';
export type ForkImportance = 'onemli' | 'belki' | 'gereksiz';
export interface ForkFlag {
  sev: 'warn' | 'danger';
  kind: string;
  note: string;
  file?: string | null;
}
export interface ForkEntry {
  name: string;
  base: string;
  ahead: number;
  behind: number;
  files: number;
  add: number;
  del: number;
  commits: string[];
  fileNames: string[];
  flags: ForkFlag[];
  importance: ForkImportance;
  risk: ForkRisk;
  summary: string;
  reason: string;
  related: string[];
  difficulty?: 'kolay' | 'orta' | 'zor' | null;
  byAi: boolean;
}
export interface ForkReport {
  repos: string[];
  listed: number;
  forks: ForkEntry[];
  unchanged: string[];
  unscanned: string[];
  ai: boolean;
  summary: string;
  next: string;
}

export const RISK_NAME: Record<ForkRisk, string> = { temiz: 'Temiz', supheli: 'Şüpheli', tehlikeli: 'Tehlikeli' };
export const IMPORTANCE_NAME: Record<ForkImportance, string> = { onemli: 'Önemli', belki: 'Belki', gereksiz: 'Gereksiz' };

/** J3: işe eklenecek GitHub verisi (Rust `zody::Feed`). Yalnız Yaz seviyesinde; veri iş başlarken okunur. */
export type GithubFeed = { kind: 'repos' | 'allforks' } |{ kind: 'forks' | 'issues' | 'pulls'; repo: string };
export type GithubFeedKind = 'none' | GithubFeed['kind'];

export const GITHUB_FEEDS: { id: GithubFeedKind; name: string; hint: string }[] = [
  { id: 'none', name: 'Yok', hint: '' },
  { id: 'repos', name: 'Depolarım', hint: 'Kendi depoların: son push, fork ve açık iş sayıları' },
  { id: 'forks', name: 'Forklar', hint: 'Fork analizi: ön eleme, kurallı güvenlik taraması, AI notu (kod indirilmez)' },
  { id: 'allforks', name: 'Tüm forklarım', hint: 'Bütün depolarımın forkları (en çok 10 depo, 20 karşılaştırma)' },
  { id: 'issues', name: "Issue'lar", hint: "Açık issue'lar (en son güncellenen 30)" },
  { id: 'pulls', name: "PR'lar", hint: "Açık PR'lar (en son güncellenen 30)" },
];

export function githubFeed(kind: GithubFeedKind, repo: string): GithubFeed | null {
  if (kind === 'none') return null;
  if (kind === 'repos' || kind === 'allforks') return { kind };
  return repo ? { kind, repo } : null;
}

export interface GithubStatus {
  enabled: boolean;
  gh: boolean;
  token: boolean;
  /** N1: Zody'nin nöbeti (açılışta AI'sız GitHub bakışı). */
  watch: boolean;
  /** N2: yeni fork bulununca sormadan incele. */
  watchReview: boolean;
  /** N3/N4: nöbetin neye baktığı. */
  watchChecks: WatchChecks;
}

export interface WatchChecks {
  forks: boolean;
  ci: boolean;
  requests: boolean;
  local: boolean;
}

export const WATCH_CHECKS: { id: keyof WatchChecks; name: string }[] = [
  { id: 'forks', name: 'Yeni forklar' },
  { id: 'ci', name: 'Kırık CI' },
  { id: 'requests', name: 'Bekleyen istekler' },
  { id: 'local', name: 'Push edilmemiş iş' },
];

/** N3: kırık CI ve bekleyen istekler (Rust `nobet_ek::Extra`). */
export interface WatchExtra {
  ciRed: string[];
  newIssues: number;
  newPulls: number;
  issueRepos: string[];
  reviews: number;
  reviewNames: string[];
  /** N4: push edilmemiş ya da günlerdir kaydedilmemiş yerel iş. */
  local?: { name: string; ahead: number; staleDays: number }[];
}

/** N1: nöbetin bulduğu (Rust `jobs::nobet::Found`, olay `zody://watch-found`). */
export interface WatchFound {
  first: boolean;
  known: number;
  newCount: number;
  pushedCount: number;
  new: string[];
  pushed: string[];
  /** N2: "Kendiliğinden incele" ile başlayan işin numarası. */
  job?: number | null;
  extra?: WatchExtra | null;
}

function names(list: string[], total: number): string {
  const shown = list.slice(0, 3).join(', ');
  return total > 3 ? `${shown} ve ${total - 3} tane daha` : shown;
}

/** N3: ek bakışların satırları ve en önemli çentik notu. */
function extraLines(x: WatchExtra | null | undefined): { lines: string[]; notice: string | null; urgent: string | null } {
  if (!x) return { lines: [], notice: null, urgent: null };
  const lines: string[] = [];
  const short = (repo: string) => repo.split('/')[1] ?? repo;
  for (const r of x.ciRed.slice(0, 3)) lines.push(`${short(r)} ana dalında testler kırık`);
  const fresh = [x.newIssues ? `${x.newIssues} yeni issue` : '', x.newPulls ? `${x.newPulls} yeni PR` : ''].filter(Boolean).join(', ');
  if (fresh) lines.push(`${fresh} geldi (${x.issueRepos.map(short).join(', ')})`);
  if (x.reviews) lines.push(`${x.reviews} PR incelemeni bekliyor (${names(x.reviewNames, x.reviews)})`);
  const local = x.local ?? [];
  for (const u of local.slice(0, 3)) {
    const what = [u.ahead ? `${u.ahead} commit push edilmemiş` : '', u.staleDays ? `${u.staleDays} gündür kaydedilmemiş değişiklik var` : ''].filter(Boolean).join(', ');
    lines.push(`${u.name}: ${what}`);
  }
  const ci = x.ciRed[0];
  const urgent = ci ? `${short(ci)} ana dalında test kırık` : null;
  const unsaved = local[0] ? (local.length > 1 ? `${local.length} depoda kaydedilmemiş iş var` : `${local[0].name} deposunda kaydedilmemiş iş var`) : null;
  const notice = urgent ?? (x.reviews ? `${x.reviews} PR incelemeni bekliyor` : unsaved ?? (fresh ? `${fresh} geldi` : null));
  return { lines, notice, urgent };
}

/** N1–N3: nöbetin Zody cümlesi. İlk bakışta forklar yalnız tanınır; sonra yeni fork / yeni push. Kırık CI ve
 *  bekleyen istekler ayrı satırlarda. `ask`: İncele/Sonra kartı (kendiliğinden inceleme başladıysa sorulmaz). */
export function watchText(f: WatchFound): { text: string; notice: string | null; ask: boolean; lines: string[] } {
  const x = extraLines(f.extra);
  if (f.first) {
    const text = f.known > 0 ? `${f.known} forkunu tanıdım. Bundan sonra yeni gelenleri söyleyeceğim.` : 'GitHub\'a baktım, henüz forkun yok. Gelirse söyleyeceğim.';
    return { text, notice: x.notice, ask: false, lines: x.lines };
  }
  const parts: string[] = [];
  if (f.newCount > 0) parts.push(`${f.newCount} yeni fork var (${names(f.new, f.newCount)})`);
  if (f.pushedCount > 0) parts.push(`${f.pushedCount} fork yeni değişiklik almış (${names(f.pushed, f.pushedCount)})`);
  if (!parts.length) {
    return x.lines.length ? { text: 'Depolarına baktım, şunlar dikkatini istiyor:', notice: x.notice, ask: false, lines: x.lines } : { text: '', notice: null, ask: false, lines: [] };
  }
  const head = f.newCount > 0 ? `${f.newCount} yeni fork var` : `${f.pushedCount} fork değişmiş`;
  if (f.job) return { text: `${parts.join(', ')}. İncelemeye başladım, bitince haber veririm.`, notice: x.urgent ?? `${head}, inceliyorum`, ask: false, lines: x.lines };
  return { text: `${parts.join(', ')}. İnceleyeyim mi?`, notice: x.urgent ?? `${head}, inceleyeyim mi?`, ask: true, lines: x.lines };
}

export interface GithubCheck {
  via: 'gh' | 'token' | 'none';
  login?: string | null;
  problem?: string | null;
}

export interface JobsChanged {
  chips: JobChip[];
  ended: { id: number; title: string; ok: boolean; warn?: boolean; note?: string | null; next?: string | null } | null;
}

export const LEVELS: { id: JobLevel; name: string; hint: string }[] = [
  { id: 'yaz', name: 'Yaz', hint: 'Araç yok: rapor, özet, plan, serbest iş' },
  { id: 'oku', name: 'Oku', hint: 'Seçtiğin klasörü yalnız okur, hiçbir şeyi değiştirmez' },
];

export const MODELS: { id: JobModel; name: string }[] = [
  { id: 'sonnet', name: 'Sonnet 5.5' },
  { id: 'opus', name: 'Opus 5.5' },
];

export const EFFORTS: { id: JobEffort; name: string }[] = [
  { id: 'low', name: 'Düşük' },
  { id: 'medium', name: 'Orta' },
  { id: 'high', name: 'Yüksek' },
];

export const STATE_NAME: Record<JobState, string> = {
  queued: 'Sırada',
  running: 'Çalışıyor',
  done: 'Bitti',
  failed: 'Olmadı',
  stopped: 'Durduruldu',
  interrupted: 'Yarıda kaldı',
  waiting: 'Limit açılınca başlayacak',
};

const DONE = ['İşin hazır! Defter\'de seni bekliyor 📒', 'Bitti! Bakmak ister misin? 👀', 'Hallettim, sonuç Defter\'de ✨'];
const FAILED = ['Bu işi bitiremedim, Defter\'e not düştüm', 'Bir yerde takıldım; nedenini Defter\'e yazdım'];

/** İş bitince çentik notu: Zody'nin kısa cümlesi + işin başlığı. */
export function endedNote(e: NonNullable<JobsChanged['ended']>): { title: string; detail: string; mood: 'done' | 'error' | 'attention' } {
  // J4: kötü haber yumuşak ama net ("şüpheli" kelimesi saklanmaz); sayılı sonuç varsa onu söyler.
  if (e.ok && e.warn) return { title: 'Bir forkta şüpheli bir değişiklik var, açmadan önce bak.', detail: e.note ?? e.title, mood: 'attention' };
  if (e.ok && e.note) return { title: `Bitti! ${e.note}`, detail: e.title, mood: 'done' };
  return { title: pick(`job:${e.id}`, e.ok ? DONE : FAILED), detail: e.title, mood: e.ok ? 'done' : 'error' };
}

/** Ayarlar'daki Defter sayfasının kimliği. */
export const JOBS_PAGE = 'isler';

/** Ayarlar'daki Defter sayfasını bir işle açar (kimlik pencereler arası ortak localStorage'dan okunur). */
export function openDefter(id: string | number): void {
  try {
    localStorage.setItem('zodyvel.settings.page', JOBS_PAGE);
    localStorage.setItem('zodyvel.jobs.open', String(id));
  } catch {
    // Depo kapalıysa pencere son sayfasıyla açılır.
  }
  void call('open_settings', { page: JOBS_PAGE });
}
