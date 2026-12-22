// J6 küçük işler (plan v2 §3.5): cümleyle iş kaydetme ("bunu her pazartesi yap"), kayıtlı işi adıyla çağırma
// ve AI'sız kısa durum raporu. Saf ve AI'sız: hiçbir şey başlatmaz/kaydetmez; kayıt ve başlatma yalnız sohbetteki
// kartların düğmeleriyle (yazı ya da ses kendi kendine bir şey yapamaz).

import { fold, TEMPLATES, type JobPlan, type TemplateId } from './job-match';
import type { JobEffort, JobModel } from './jobs';
import type { RepoView } from './localgit';

/** Rust `jobs::small::When`: `days` bit 0 = Pazartesi … bit 6 = Pazar. */
export interface JobWhen {
  days: number;
  hour: number;
  minute: number;
}

/** Rust `jobs::small::Saved`. */
export interface SavedJob {
  id: number;
  name: string;
  template: TemplateId;
  ask: string;
  repo: string;
  model: JobModel;
  effort: JobEffort;
  when?: JobWhen | null;
  created: number;
}

/** Rust `zody::RepoStat`. */
export interface RepoStat {
  name: string;
  private: boolean;
  fork: boolean;
  archived: boolean;
  forks: number;
  open: number;
  pushed: string;
}

const EVERY = 0x7f;
const WEEKDAYS = 0x1f;
const WEEKEND = 0x60;
export const DAY_NAMES = ['Pazartesi', 'Salı', 'Çarşamba', 'Perşembe', 'Cuma', 'Cumartesi', 'Pazar'];
// Uzun olan önce: "pazartesi" "pazar"dan, "cumartesi" "cuma"dan önce denenir.
const DAY_KEYS: [string, number][] = [['pazartesi', 0], ['cumartesi', 5], ['çarşamba', 2], ['perşembe', 3], ['salı', 1], ['cuma', 4], ['pazar', 6]];

/** Cümledeki zaman: "her pazartesi", "hafta içi her gün saat 8'de", "her cuma akşam 6". Gün yoksa null. */
export function parseWhen(text: string): JobWhen | null {
  const t = fold(text);
  let days = 0;
  for (const word of t.split(' ')) {
    const hit = DAY_KEYS.find(([k]) => word.startsWith(k));
    if (hit) days |= 1 << hit[1];
  }
  if (/hafta içi/.test(t)) days |= WEEKDAYS;
  else if (/hafta sonu/.test(t)) days |= WEEKEND;
  else if (!days && /(her gün|hergün|günlük|her sabah|her akşam|her gece|her öğle)/.test(t)) days = EVERY;
  else if (!days && /(her hafta|haftalık|haftada bir)/.test(t)) days = 1; // gün söylenmediyse Pazartesi
  if (!days) return null;
  const evening = /(akşam|gece)/.test(t);
  // Saat için noktalama korunur (fold ":" ve "." siler).
  const low = text.toLocaleLowerCase('tr').replace(/[’`´]/g, "'");
  const m = low.match(/saat (\d{1,2})(?:[:.](\d{2}))?/) ?? low.match(/(?:^|\s)(\d{1,2})[:.](\d{2})(?=\s|$|'|,)/) ?? low.match(/(?:^|\s)(\d{1,2})'?(?:da|de|ta|te)(?=\s|$)/);
  let hour = /akşam/.test(t) ? 18 : /gece/.test(t) ? 21 : /öğle/.test(t) ? 12 : 9;
  let minute = 0;
  if (m) {
    hour = Number(m[1]);
    minute = m[2] ? Number(m[2]) : 0;
    if (evening && hour < 12) hour += 12;
  }
  if (hour > 23 || minute > 59) return null;
  return { days, hour, minute };
}

export function whenLabel(w: JobWhen): string {
  const clock = `${String(w.hour).padStart(2, '0')}:${String(w.minute).padStart(2, '0')}`;
  const days =
    w.days === EVERY ? 'Her gün'
    : w.days === WEEKDAYS ? 'Hafta içi'
    : w.days === WEEKEND ? 'Hafta sonu'
    : `Her ${DAY_NAMES.filter((_, i) => w.days & (1 << i)).join(', ')}`;
  return `${days} ${clock}`;
}

const SAVE_REF = /^(zody\s*,?\s*)?(bunu|bu işi|şunu|onu|son işi)\b/;
const SAVE_VERB = /(kaydet|şablon|hatırla|\bher\b|haftalık|günlük|hafta içi|hafta sonu)/;

/** "bunu her pazartesi yap", "bu işi 'haftalık rapor' adıyla kaydet": son iş kartını kaydetme isteği; değilse null. */
export function matchSave(raw: string): { when: JobWhen | null; name: string | null } | null {
  const t = fold(raw);
  if (!SAVE_REF.test(t) || !SAVE_VERB.test(t)) return null;
  const quoted = raw.match(/["“'‘]([^"”'’]{2,40})["”'’]\s*ad/);
  const named = raw.match(/\badı\s+(.{2,40}?)\s+olsun/i);
  return { when: parseWhen(raw), name: (quoted?.[1] ?? named?.[1] ?? '').trim() || null };
}

const RUN = /(çalıştır|başlat|yap|tekrarla|yine)/;

/** "haftalık raporu çalıştır": adı geçen kayıtlı iş (en uzun ad önce); yoksa null. */
export function matchSaved(raw: string, saved: readonly SavedJob[]): SavedJob | null {
  const t = ` ${fold(raw)} `;
  if (!RUN.test(t)) return null;
  return [...saved].sort((a, b) => b.name.length - a.name.length).find(s => s.name.length >= 3 && t.includes(fold(s.name))) ?? null;
}

/** Kayıtlı işten başlatma kartı planı (model/effort kayıttan). */
export function savedPlan(s: SavedJob): JobPlan {
  return { template: s.template, ask: s.ask, repo: s.repo, pick: { model: s.model, effort: s.effort }, saved: s.name };
}

/** Kaydetme kartının varsayılan adı. */
export function defaultName(plan: JobPlan, when: JobWhen | null): string {
  const base = TEMPLATES[plan.template].name;
  if (!when) return plan.template === 'free' ? plan.ask.slice(0, 40) : base;
  const prefix = when.days === EVERY || when.days === WEEKDAYS ? 'Günlük' : 'Haftalık';
  return `${prefix} ${base.toLocaleLowerCase('tr')}`.slice(0, 40);
}

export interface QuickReport {
  lines: string[];
  /** Yapılacaklara eklenebilecek tek adım. */
  next: string | null;
}

const DAY_MS = 24 * 3600 * 1000;

/**
 * AI'sız kısa durum raporu: bu bilgisayardaki depolar (Depolarım modülü) + GitHub sayıları. Yalnız ad ve sayı;
 * dosya içeriği, issue metni yok. `null`: o kaynak kapalı ya da okunamadı.
 */
export function quickReport(local: readonly RepoView[] | null, gh: readonly RepoStat[] | null, now: Date): QuickReport {
  const lines: string[] = [];
  let next: string | null = null;
  if (local) {
    const ok = local.filter(r => !r.error);
    const dirty = ok.map(r => ({ r, n: r.files.length + r.more })).filter(x => x.n > 0).sort((a, b) => b.n - a.n);
    const ahead = ok.filter(r => r.ahead > 0).sort((a, b) => b.ahead - a.ahead);
    const behind = ok.filter(r => r.behind > 0);
    lines.push(
      ok.length === 0 ? 'Bu bilgisayarda izlediğim depo yok.'
      : dirty.length === 0 ? `Bu bilgisayardaki ${ok.length} deponun hepsi temiz.`
      : `Bu bilgisayarda ${ok.length} depo; ${dirty.length} tanesinde commit bekleyen değişiklik var (en çok ${dirty[0]!.r.name}: ${dirty[0]!.n}).`,
    );
    if (ahead.length) lines.push(`${ahead.length} depo push bekliyor (${ahead[0]!.name} ${ahead[0]!.ahead} commit önde).`);
    if (behind.length) lines.push(`${behind.length} depo geride; çekmek gerekebilir (${behind.map(r => r.name).slice(0, 3).join(', ')}).`);
    if (dirty[0]) next = `${dirty[0].r.name} deposundaki ${dirty[0].n} değişikliği gözden geçirip commitle`;
    else if (ahead[0]) next = `${ahead[0].name} deposunu pushla`;
  }
  if (gh) {
    const live = gh.filter(r => !r.archived);
    const open = live.filter(r => r.open > 0).sort((a, b) => b.open - a.open);
    const total = open.reduce((s, r) => s + r.open, 0);
    const recent = live.filter(r => r.pushed && now.getTime() - Date.parse(r.pushed) <= 7 * DAY_MS).length;
    const forked = live.filter(r => !r.fork && r.forks > 0).length;
    lines.push(`GitHub'da ${live.length} depo; son 7 günde ${recent} tanesine push var.`);
    lines.push(total ? `Açık issue/PR toplam ${total} (en çok ${open[0]!.name}: ${open[0]!.open}).` : 'Açık issue ya da PR yok.');
    if (forked) lines.push(`${forked} deponun forku var; "forklarımı incele" dersen bakarım.`);
    if (!next && open[0]) next = `${open[0].name} açık issue/PR'larına bak`;
  }
  if (!local && !gh) lines.push("Ne Depolarım ne GitHub erişimim açık; Ayarlar'dan açarsan buraya sayılar gelir.");
  return { lines, next };
}
