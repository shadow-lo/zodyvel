// Z3: ilk açılan alanın kısa satırları (design/zody-tema.html "Zody: ilk açılan alan"). Sahnenin (lib/scene.ts)
// gösterdiği tek işin altında, en acilden başlayarak en çok GLANCE_MAX satır: sahnede olmayan oturumlar (seni
// bekleyen önce), yeni biten/hata veren oturumlar, bugünün sıradaki planı ve sıradaki yapılacak. Kokpit göz
// atmasındaki "şeritler" fikrinin tek sütunlu, sade hâli. Saf fonksiyonlar; zamanlayıcı yok, dakika
// çözünürlüğü yeter. Girdiye kapalı modülün verisi hiç verilmez (çağıran süzer).
import { firstWords } from './cockpit';
import { t } from './i18n';
import { since } from './format';
import { DONE_FRESH_MS, type Scene } from './scene';
import type { AgentSession, AgentStatus, CalEvent, Todo } from './types';
import type { DotState } from './dots';
import { isoDay, nextPlan } from './agenda';

/** Satır en çok bu kadar; ada boyu satır başına GLANCE_LINE_H uzar (lib/levels.ts MINI'nin üstüne). */
export const GLANCE_MAX = 3;
export const GLANCE_LINE_H = 30;
/** Bugünün planı bu kadar yakınsa satıra girer (daha uzaktaki plan ilk bakışta gürültü). */
export const PLAN_SOON_MS = 3 * 60 * 60_000;

export type GlanceTone = 'wait' | 'work' | 'done' | 'error' | 'limit' | 'plan' | 'todo';

// ---------- R2: oturum satırları (eskiz v2 "A · Satır listesi") ----------
// Her oturum iki satırlık kendi kartında, sağda kendi küçük Dots'u. İki ya da daha çok canlı oturum varken
// (Zody temasında) sahnedeki oturum da listeye iner ve hero küçülür: çalışan her şey tek bakışta.

/** Oturum satırının ada boyuna eklediği yükseklik (kart 40 px + 4 px boşluk). */
export const SESSION_ROW_H = 44;
/** Liste kipinde en çok bu kadar oturum satırı; fazlası alt satırdaki "AI"da kalır. */
export const SESSION_MAX = 4;
/** Liste kipinde hero küçülür; ada MINI boyundan bu kadar kısalır. */
export const HERO_COMPACT_SAVE = 64;
/** Liste kipinde satırların üstündeki "Oturumlar" başlığı (18 px + 4 px boşluk). */
export const ROWS_HEAD_H = 22;

export interface GlanceLine {
  key: string;
  tone: GlanceTone;
  /** Kalın kısa etiket: proje adı, "Ajanda", "Sıradaki". */
  label: string;
  text: string;
  /** Sağdaki sayı/zaman. */
  right: string;
  /** Tıklanınca: oturum ayrıntısı ya da bölüm. */
  go: { session: string } | { tab: 'todos' | 'agenda' };
  /** R2: oturum satırının kendi Dots durumu (iki satırlık kart); null: tek satırlık sade şerit (plan, yapılacak). */
  dot: DotState | null;
}

export interface GlanceInput {
  scene: Scene;
  agents: readonly (Pick<AgentSession, 'id' | 'project' | 'status' | 'statusSince' | 'turnStartedAt' | 'step' | 'lastReply'> &
    Partial<Pick<AgentSession, 'steps' | 'limit' | 'holding'>>)[];
  /** R2 liste kipi (rowsMode): sahnedeki oturum da satıra girer. */
  all?: boolean;
  /** Yapılacaklar modülü kapalıysa null. */
  todos: readonly Todo[] | null;
  /** Ajanda modülü kapalıysa null. */
  events: CalEvent[] | null;
  now: number;
}

const RANK: Partial<Record<AgentStatus, number>> = { waiting_approval: 0, waiting_input: 1, running: 2, error: 3, done: 4 };

function hhmm(ms: number): string {
  const d = new Date(ms);
  return `${String(d.getHours()).padStart(2, '0')}:${String(d.getMinutes()).padStart(2, '0')}`;
}

function sessionLine(a: GlanceInput['agents'][number], now: number): GlanceLine | null {
  const go = { session: a.id };
  const said = firstWords(a.lastReply, 80);
  if (a.limit) {
    const text = a.limit.ready ? 'Limit yenilendi, devam bekliyor' : a.limit.resetsAt ? `Limit doldu · ${hhmm(a.limit.resetsAt)} devam` : 'Limit doldu';
    return { key: a.id, tone: 'limit', label: a.project, text, right: 'limit', go, dot: 'limit' };
  }
  switch (a.status) {
    case 'waiting_approval':
      return { key: a.id, tone: 'wait', label: a.project, text: 'onayını bekliyor', right: since(a.statusSince, now), go, dot: 'onay' };
    case 'waiting_input':
      return { key: a.id, tone: 'wait', label: a.project, text: 'cevabını bekliyor', right: since(a.statusSince, now), go, dot: 'onay' };
    case 'running': {
      // Son adım sürüyorsa bir araç çalışıyor (turuncu), yoksa düşünüyor (mor nabız); lib/dots.ts ile aynı ayrım.
      const busy = a.steps?.at(-1)?.state === 'now';
      const text = a.step || said || (busy ? 'çalışıyor' : 'düşünüyor…');
      return { key: a.id, tone: 'work', label: a.project, text, right: since(a.turnStartedAt ?? a.statusSince, now), go, dot: a.holding ? 'arkada' : busy ? 'calisiyor' : 'dusunuyor' };
    }
    case 'error':
    case 'done':
      if (now - a.statusSince >= DONE_FRESH_MS) return null;
      return { key: a.id, tone: a.status, label: a.project, text: a.status === 'error' ? a.step || 'hata verdi' : said || t('bitti'), right: since(a.statusSince, now), go, dot: a.status === 'error' ? 'hata' : 'bitti' };
    default:
      return null;
  }
}

/** Limite takılan oturum sırada çalışanın hemen ardından gelir. */
const rank = (a: GlanceInput['agents'][number]) => (a.limit ? 2.5 : RANK[a.status]!);

/** Satırlarda görünecek oturumlar, en acil önce. */
function liveSessions(agents: GlanceInput['agents'], now: number): GlanceLine[] {
  return agents
    .filter(a => RANK[a.status] !== undefined)
    .sort((a, b) => rank(a) - rank(b) || b.statusSince - a.statusSince)
    .map(a => sessionLine(a, now))
    .filter((l): l is GlanceLine => l !== null);
}

/** R2 liste kipi: iki ya da daha çok canlı oturum var ve sahne tek işi tam ekranda göstermiyor. */
export function rowsMode(scene: Scene, agents: GlanceInput['agents'], now: number): boolean {
  if (scene.kind === 'approval' || scene.kind === 'remote') return false;
  return liveSessions(agents, now).length >= 2;
}

/** Liste kipinde küçülen hero'nun cümleleri: kaç iş sürüyor, kaçı seni bekliyor. */
export function rowsSay(lines: readonly GlanceLine[]): { title: string; say: string } {
  const s = lines.filter(l => l.dot);
  const wait = s.filter(l => l.tone === 'wait').length;
  const live = s.filter(l => l.tone === 'work' || l.tone === 'wait' || l.tone === 'limit').length;
  const head = live > 0 ? `${live} iş sürüyor` : `${s.length} oturum`;
  if (wait === 1) return { title: `${head}, biri seni bekliyor`, say: 'Sarı satıra tıkla, gerisini ben takip ediyorum.' };
  if (wait > 1) return { title: `${head}, ${wait} tanesi seni bekliyor`, say: 'Sarı satırlara tıkla, gerisini ben takip ediyorum.' };
  if (s.some(l => l.tone === 'error')) return { title: head, say: 'Biri hata verdi, kırmızı satıra bir bak.' };
  return { title: head, say: 'Hepsini ben takip ediyorum, bitince haber veririm.' };
}

/** Satırların ada boyuna eklediği toplam yükseklik (liste kipinde hero küçülmesi düşülür). */
export function glanceHeight(lines: readonly GlanceLine[], rows: boolean): number {
  const h = lines.reduce((n, l) => n + (l.dot ? SESSION_ROW_H : GLANCE_LINE_H), 0);
  return rows ? h + ROWS_HEAD_H - HERO_COMPACT_SAVE : h;
}

/** Sahnenin altındaki kısa satırlar. Onay ve uzaktan sahnesinde satır yok (tek iş tam ekranda). */
export function glanceLines(i: GlanceInput): GlanceLine[] {
  if (i.scene.kind === 'approval' || i.scene.kind === 'remote') return [];
  const out = liveSessions(i.all ? i.agents : i.agents.filter(a => a.id !== i.scene.lead), i.now);
  // Liste kipinde oturumlar SESSION_MAX'a kadar, altında en çok bir sade satır (plan ya da yapılacak).
  if (i.all && out.length > SESSION_MAX) out.length = SESSION_MAX;
  const max = i.all ? out.length + 1 : GLANCE_MAX;
  if (i.events?.length) {
    const now = new Date(i.now);
    const next = nextPlan(i.events, now, { horizon: 0, allDay: false });
    if (next && next.date === isoDay(now) && next.start !== null) {
      const at = new Date(now.getFullYear(), now.getMonth(), now.getDate(), 0, next.start).getTime();
      if (at - i.now <= PLAN_SOON_MS) out.push({ key: `plan:${next.event.id}`, tone: 'plan', label: 'Ajanda', text: next.event.title, right: next.event.time ?? '', go: { tab: 'agenda' }, dot: null });
    }
  }
  const open = i.todos?.filter(t => !t.done) ?? [];
  if (open[0]) out.push({ key: `todo:${open[0].id}`, tone: 'todo', label: 'Sıradaki', text: open[0].text, right: open.length > 1 ? `${open.length} iş` : '1 iş', go: { tab: 'todos' }, dot: null });
  // Yer azsa en acil olanlar kalır; ama sıradaki yapılacak oturum kalabalığında kaybolmasın (son satır onun).
  if (out.length > max) {
    const todo = out.at(-1)!.tone === 'todo' ? out.pop()! : null;
    out.length = todo ? max - 1 : max;
    if (todo) out.push(todo);
  }
  return out;
}

/** Boştaki selamın altındaki tek cümle (eskizdeki `say`). Satırlarda olanı tekrarlamaz, yalnız havayı söyler.
 *  Z4: müzik çalarken şeritteki adı tekrar etmez, yalnız "müzik eşliğinde" der. */
export function idleSay(i: { asleep: boolean; openTodos: number; tired: boolean; playing?: boolean }): string {
  if (i.asleep) return 'Sessizdeyim. İhtiyacın olunca buradayım.';
  if (i.tired) return 'Uzun süredir çalışıyorsun. Kısa bir mola iyi gelir.';
  const calm = i.playing ? 'Müzik eşliğinde her şey sakin.' : 'Her şey sakin.';
  if (i.openTodos > 0) return `${calm} ${i.openTodos} yapılacağın var.`;
  return i.playing ? `${calm} Keyfini çıkar.` : `${calm} İhtiyacın olunca buradayım.`;
}

// ---------- Z4: müzik şeridi (ilk açılan alanın ikinci bölümü) ----------

/** Şeridin ada boyuna eklediği yükseklik (kart 56 px + üst boşluk 8 px). */
export const MUSIC_STRIP_H = 64;

/** Şerit görünür mü: çalan/duraklatılmış parça var (modül kapalıysa çağıran null verir), sahne tek işi tam
 *  ekranda göstermiyor (onay, uzaktan). Müzik sahnesi Zody alanına döner, müzik şeride iner. */
export function musicStripOn(scene: Scene, music: { title: string } | null): boolean {
  if (!music || !music.title) return false;
  return scene.kind !== 'approval' && scene.kind !== 'remote';
}

/** Tekerlekle ses: yukarı +2, aşağı −2, 0–100 arasında (Windows'un kendi adımı gibi ince). */
export function wheelLevel(level: number, deltaY: number): number {
  if (deltaY === 0) return level;
  return Math.max(0, Math.min(100, Math.round(level + (deltaY < 0 ? 2 : -2))));
}

// ---------- R2: İşlerim şeridi (Zody'nin işleri) ----------
// Zody'ye verilen işler: kesik kenar sürüyor, düz yeşil sonuç hazır. Veriyi J1 (görev altyapısı) doldurur;
// şimdilik liste boş ve şerit hiç görünmez (yer ve bileşen hazır, boy hesabı da).

export interface JobChip {
  id: string;
  title: string;
  /** Kısa alt yazı: model, ilerleme ya da "Sonuç hazır". */
  sub: string;
  dot: DotState;
  /** Sonuç hazır (düz yeşil kenar). */
  ready: boolean;
}

/** Şeridin ada boyuna eklediği yükseklik (başlık 22 px + kart 40 px + boşluk). */
export const JOBS_STRIP_H = 68;
/** Şeritte en çok bu kadar iş kartı. */
export const JOBS_MAX = 3;

// ─── Karşılama mini menüsü (Özellikler › "Karşılamada mini menü", varsayılan kapalı) ───────────────

/** Mini menüde onay/uzaktan dışındaki her sahnede ızgaralı küçük menü çizilir; tek iş tam ekranda kalır. */
export function menuOn(enabled: boolean, scene: Scene): boolean {
  return enabled && scene.kind !== 'approval' && scene.kind !== 'remote';
}

/** Bir oturumun kendi Dots durumu (oturum satırıyla aynı kural); eskimiş bitti/hata sessiz "bekliyor". */
export function agentDot(a: GlanceInput['agents'][number], now: number): DotState {
  if (a.limit) return 'limit';
  switch (a.status) {
    case 'waiting_approval':
    case 'waiting_input':
      return 'onay';
    case 'running':
      return a.holding ? 'arkada' : a.steps?.at(-1)?.state === 'now' ? 'calisiyor' : 'dusunuyor';
    case 'error':
      return now - a.statusSince < DONE_FRESH_MS ? 'hata' : 'bekliyor';
    case 'done':
      return now - a.statusSince < DONE_FRESH_MS ? 'bitti' : 'bekliyor';
    default:
      return 'bekliyor';
  }
}
