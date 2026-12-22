// J2: Zody'ye doğal dille verilen işi bir iş şablonuna çeviren yerel eşleştirici. Saf ve AI'sız: hiçbir şey
// başlatmaz, yalnız "şunu anladım" önerisi üretir. İşi sohbetteki başlatma kartının "Başlat" düğmesi açar
// (yazı ya da ses kendi kendine iş başlatamaz). Eşleşmezse null: sohbet zinciri sıradaki beyne geçer.

import type { GithubFeed, JobEffort, JobLevel, JobModel } from './jobs';

export type TemplateId = 'forks' | 'issues' | 'pulls' | 'report' | 'free';

export interface JobTemplate {
  id: TemplateId;
  /** Kartta "Şunu anladım:" sonrası. */
  name: string;
  level: JobLevel;
  /** GitHub verisi gerekiyorsa türü; `repo` gerekenlerde kart depo seçtirir. */
  feed: GithubFeed['kind'] | null;
  model: JobModel;
  effort: JobEffort;
  /** Kartta gösterilen kaba süre. */
  eta: string;
  /** İsteğin altına eklenen talimat (AI'a). */
  brief: string;
}

// J4: biçim (JSON şeması) ve güvenlik kuralları Rust'ta (jobs/forks.rs); burada yalnız amaç.
const FORK_BRIEF = 'Forkları önem (işe yarar mı) ve güvenlik riski açısından değerlendir.';

export const TEMPLATES: Record<TemplateId, JobTemplate> = {
  forks: { id: 'forks', name: 'Fork analizi', level: 'yaz', feed: 'forks', model: 'sonnet', effort: 'medium', eta: '2–10 dk', brief: FORK_BRIEF },
  issues: {
    id: 'issues',
    name: 'Issue özeti',
    level: 'yaz',
    feed: 'issues',
    model: 'sonnet',
    effort: 'low',
    eta: '2–5 dk',
    brief: "Ekteki açık issue'ları kısa bir listede özetle: her biri tek satır (ne istiyor, ne kadar acil). Benzerleri grupla. En sona tek satır yaz: \"Sıradaki adım: …\" (tek, somut bir iş).",
  },
  pulls: {
    id: 'pulls',
    name: 'PR özeti',
    level: 'yaz',
    feed: 'pulls',
    model: 'sonnet',
    effort: 'low',
    eta: '2–5 dk',
    brief: "Ekteki açık PR'ları kısa bir listede özetle: her biri tek satır (ne değiştiriyor, hazır mı, risk var mı). En sona tek satır yaz: \"Sıradaki adım: …\" (tek, somut bir iş).",
  },
  report: {
    id: 'report',
    name: 'Proje durum raporu',
    level: 'yaz',
    feed: 'repos',
    model: 'sonnet',
    effort: 'low',
    eta: '2–5 dk',
    brief: 'Ekteki depo listesinden kısa bir durum raporu yaz: hangi depo canlı, nerede bekleyen iş (açık issue/PR, fork) var. Kısa tut, en sona tek satır yaz: "Sıradaki adım: …" (tek, somut bir iş).',
  },
  free: { id: 'free', name: 'Serbest iş', level: 'yaz', feed: null, model: 'sonnet', effort: 'medium', eta: 'birkaç dk', brief: '' },
};

export interface JobPlan {
  template: TemplateId;
  /** Kullanıcının cümlesi (Defter'de başlık olur). */
  ask: string;
  /** Cümlede geçen `sahip/ad` (doğrulanmış) ya da boş. */
  repo: string;
  /** J6: kayıtlı işten gelir; kart bu model/effort ile açılır. */
  pick?: { model: JobModel; effort: JobEffort };
  /** J6: kayıtlı işin adı (kartta görünür). */
  saved?: string;
}

/** Türkçe küçük harf, noktalama boşluğa (depo adındaki '/' korunur). */
export function fold(text: string): string {
  return text
    .toLocaleLowerCase('tr')
    .replace(/[’`´]/g, "'")
    .replace(/[!?;,.:"“”()[\]{}…]/g, ' ')
    .replace(/\s+/g, ' ')
    .trim();
}

// GitHub kuralı: sahip harf/rakam/tire (en çok 39), ad harf/rakam/._- (en çok 100). Rust `valid_repo` ile aynı.
const REPO = /(?:^|[\s(])([A-Za-z0-9](?:[A-Za-z0-9-]{0,38})\/[A-Za-z0-9._-]{1,100})(?=$|[\s),!?;:]|\.(?:\s|$))/;

export function repoIn(text: string): string {
  const m = text.match(REPO);
  if (!m) return '';
  const r = m[1]!.replace(/\.git$/i, '');
  return r.split('/')[1] === '.' || r.split('/')[1] === '..' ? '' : r;
}

/** Bilinen depolardan adı cümlede geçen ilki ("zodyvels forklarına bak" → "shadow-lo/Zodyvels"). */
export function guessRepo(text: string, repos: readonly string[]): string {
  const direct = repoIn(text);
  if (direct) return direct;
  const t = ` ${fold(text)} `;
  return repos.find(r => {
    const name = (r.split('/')[1] ?? '').toLocaleLowerCase('tr');
    return name.length >= 3 && t.includes(name);
  }) ?? '';
}

// İş fiilleri: "incele", "analiz et", "özetle", "bak", "tara", "listele", "rapor"…
const VERB = /(incele|analiz|özetle|özet|bak|tara|kontrol|listele|değerlendir|göz at|ne var|neler var|rapor)/;
const FORK = /\bfork/;
const ISSUE = /\bissue|sorun kayıt|hata kayıt/;
const PULL = /\bpr\b|\bpr'|pull request|çekme isteğ/;
const REPORT = /(durum rapor|proje(lerimin|min|nin)? durum|depo(larımın|larım|mun)? durum|projeler(im)? ne alemde|haftalık rapor)/;
// Serbest iş yalnız açık işaretle: "iş: …", "görev: …", "arka planda …", "araştır". Diğer cümleler sohbete kalır.
const FREE_PREFIX = /^(zody\s*[,:]?\s*)?(iş|görev)\s*:\s*(.+)$/is;
const FREE_CUE = /(arka planda|araştır)/;

/** Cümleyi bir iş önerisine çevirir; iş gibi değilse null. */
export function matchJob(raw: string): JobPlan | null {
  const ask = raw.trim().slice(0, 500);
  if (ask.length < 4) return null;
  const t = fold(ask);
  const repo = repoIn(ask);
  const prefixed = ask.match(FREE_PREFIX);
  if (prefixed) return { template: 'free', ask: prefixed[3]!.trim(), repo };
  if (FORK.test(t) && VERB.test(t)) return { template: 'forks', ask, repo };
  if (PULL.test(t) && VERB.test(t)) return { template: 'pulls', ask, repo };
  if (ISSUE.test(t) && VERB.test(t)) return { template: 'issues', ask, repo };
  if (REPORT.test(t)) return { template: 'report', ask, repo };
  if (FREE_CUE.test(t)) return { template: 'free', ask, repo };
  return null;
}

/** Fork analizinde "tüm depolarım" seçimi (kartta depo yerine). */
export const ALL_REPOS = "*";

/** "Projelerimdeki forklar", "tüm depolarımın forkları" gibi cümleler bütün depoları ister. */
export function wantsAllRepos(text: string): boolean {
  return /(projelerim|depolarım|tüm|bütün|hepsi)/.test(fold(text));
}

/** Karttaki seçim. J7: `account` 0 otomatik (daha boş olan), 1, 2; `afterReset` limit eşik üstündeyse açılınca başlar. */
export interface JobChoice {
  model: JobModel;
  effort: JobEffort;
  repo: string;
  account?: 0 | 1 | 2;
  afterReset?: boolean;
}

/**
 * `jobs_start` isteği: ilk satır kullanıcının cümlesi (Defter başlığı), altında şablon talimatı. `via: 'voice'`
 * (S2): cümle sesle geldi; Rust yalnız Yaz seviyesine izin verir ve Defter'de "sesle istendi" yazar.
 */
export function jobRequest(plan: JobPlan, choice: JobChoice, via?: 'voice') {
  const tpl = TEMPLATES[plan.template];
  const github: GithubFeed | null =
    tpl.feed === null ? null
    : tpl.feed === 'repos' ? { kind: 'repos' }
    : tpl.feed === 'forks' && choice.repo === ALL_REPOS ? { kind: 'allforks' }
    : choice.repo ? { kind: tpl.feed, repo: choice.repo }
    : null;
  const prompt = tpl.brief ? `${plan.ask}\n\n${tpl.brief}` : plan.ask;
  return { prompt, level: tpl.level, model: choice.model, effort: choice.effort, folder: null, parent: null, github, account: choice.account ?? 0, afterReset: choice.afterReset ?? false, ...(via === 'voice' && { via }) };
}

/** Depo gerekiyor ama seçilmedi: kart "Başlat"ı kapalı tutar. */
export function needsRepo(plan: JobPlan): boolean {
  const feed = TEMPLATES[plan.template].feed;
  return feed !== null && feed !== 'repos';
}

/** Hesaplardan biri bu yüzdenin altında kaldıysa büyük işten önce uyarılır (J1b limit koruması). */
export const LIMIT_GUARD_LEFT = 10;

/** Kalan limit yüzdelerinden uyarı metni; sorun yoksa null. */
export function limitWarning(lefts: readonly (number | null)[]): string | null {
  const known = lefts.filter((p): p is number => typeof p === 'number');
  if (!known.length) return null;
  const low = Math.min(...known);
  if (low > LIMIT_GUARD_LEFT) return null;
  return low <= 0 ? 'Limitin dolmuş; şimdi başlarsa yarıda kalabilir.' : `Limitinin yalnız %${Math.round(low)}'i kaldı; büyük iş yarıda kalabilir.`;
}
