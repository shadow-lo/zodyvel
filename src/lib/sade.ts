// Sade teması (themeOf(layout).compact): çubuktaki sekmeler, "…" ızgarası ve küçük ekrana sığan izin isteği.
// Çubukta en çok beş sekme durur; kapalı modülün yerine sıradaki gelir, kalanlar ızgarada. Ajanda ve Yapılacaklar
// ayrı ekran değildir, Bugün'ün içindedir. Saf veri ve fonksiyonlar (tests/sade.test.ts).
import { hm, isoDay, nextPlan, type Occurrence } from './agenda';
import { approvalText, readable } from './approval';
import { percent } from './format';
import type { Tab } from './tabs';
import { leadMeter, minutesText, modeLeft, timerLeft } from './today';
import { todoListOn, type AgentSession, type ApprovalRequest, type Battery, type CalEvent, type MeterState, type ModeDef, type ModeRun, type Settings, type ShelfItem, type Todo } from './types';

/** Sıra: önce çubuk, sonra ızgara. */
export const COMPACT_ORDER = ['ai', 'music', 'mail', 'today', 'zody', 'meters', 'modes', 'shelf', 'github', 'pc', 'apps'] as const satisfies readonly Tab[];
export type CompactTab = (typeof COMPACT_ORDER)[number];
/** Çubuktaki sekme sayısı ("…" hariç). */
export const COMPACT_BAR = 5;

/** Bu temada açılabilen bölümler; ilk sekme (AI modülü kapalıyken Ana sayfa) ve ızgara her zaman var. */
export function compactTabs(enabled: Partial<Record<Tab, boolean>>): Tab[] {
  return [...COMPACT_ORDER.filter(t => t === 'ai' || enabled[t]), 'more'];
}

/** Çubuk ve ızgara. */
export function compactBar(tabs: readonly Tab[]): { bar: Tab[]; grid: Tab[] } {
  const shown = COMPACT_ORDER.filter(t => tabs.includes(t));
  return { bar: shown.slice(0, COMPACT_BAR), grid: shown.slice(COMPACT_BAR) };
}

/** İlk sekme şu an Ana sayfa mı: oturum, bekleyen (ya da katlanan) onay ve uzaktan kontrol yokken. Aynı sekmenin iki
 *  yüzü olduğundan sekme kimliği değişmez; oturum başlayınca ekran kendiliğinden AI'a döner. */
export function firstIsHome(i: { agents: number; approvals: number; folded: number; remote: boolean }): boolean {
  return !i.agents && !i.approvals && !i.folded && !i.remote;
}

/** Ana sayfadaki en çok üç kutu. */
export const HOME_TILES = 3;
export interface HomeTile {
  id: 'plan' | 'todo' | 'music' | 'mail' | 'mode' | 'battery';
  /** TabIcon adı. */
  icon: string;
  label: string;
  value: string;
  go: Tab;
}
export interface HomeInput {
  now: Date;
  /** Kapalı modülün verisi null. */
  events: CalEvent[] | null;
  todos: readonly Todo[] | null;
  music: { title: string; playing: boolean } | null;
  /** Okunmamış mail; hesap bağlı değilse 0. */
  mail: number;
  mode: string | null;
  battery: Pick<Battery, 'percent' | 'charging'> | null;
}

/** Planın günü ve saati: "14:00", bugün değilse "29 Ara 14:00". */
export function planWhen(plan: Occurrence, now: Date): string {
  const day = plan.date === isoDay(now) ? '' : new Date(`${plan.date}T00:00`).toLocaleDateString('tr-TR', { day: 'numeric', month: 'short' });
  return [day, plan.start === null ? 'Gün boyu' : hm(plan.start)].filter(Boolean).join(' ');
}

/** Kutular: plan, iş, şarkı; verisi olmayanın yerine sıradaki (mail, mod, pil). */
export function homeTiles(i: HomeInput): HomeTile[] {
  const out: HomeTile[] = [];
  const plan = i.events && nextPlan(i.events, i.now);
  if (plan) out.push({ id: 'plan', icon: 'agenda', label: planWhen(plan, i.now), value: plan.event.title, go: 'today' });
  const open = i.todos?.filter(t => !t.done).length ?? 0;
  if (open) out.push({ id: 'todo', icon: 'todos', label: 'Yapılacak', value: `${open} iş kaldı`, go: 'today' });
  if (i.music?.playing && i.music.title) out.push({ id: 'music', icon: 'music', label: 'Çalıyor', value: i.music.title, go: 'music' });
  if (i.mail) out.push({ id: 'mail', icon: 'mail', label: 'Mail', value: `${i.mail} okunmamış`, go: 'mail' });
  if (i.mode) out.push({ id: 'mode', icon: 'modes', label: 'Açık mod', value: i.mode, go: 'modes' });
  if (i.battery) out.push({ id: 'battery', icon: 'battery', label: i.battery.charging ? 'Şarj oluyor' : 'Pil', value: percent(i.battery.percent), go: 'pc' });
  return out.slice(0, HOME_TILES);
}

/** Diğer temaların bölümleri (bildirim, widget, son açılan) bu temada nerede. */
export function compactTab(tab: Tab): Tab {
  if (tab === 'agenda' || tab === 'todos' || tab === 'clock') return 'today';
  if (tab === 'cockpit' || tab === 'inbox') return 'ai';
  return tab === 'context' ? 'shelf' : tab;
}

/** Küçük kartın komut kutusu: iki satır, satırda en az bu kadar harf sığar. Kesin sığma ayrıca ekranda ölçülür. */
export const SMALL_LINE = 44;
export const SMALL_LINES = 2;

/** İzin isteği küçük ekranda eksiksiz okunabilir mi. Riskli, kısaltılmış ya da gizli karakterli metin, dosya
 *  değişikliği (farkı görülmeli), plan ve soru hiçbir zaman küçük ekranda cevaplanmaz. */
export function fitsSmall(r: ApprovalRequest): boolean {
  if (r.kind !== 'permission' || r.files.length || !readable(r)) return false;
  return approvalText(r).split('\n').reduce((n, l) => n + Math.max(1, Math.ceil(l.length / SMALL_LINE)), 0) <= SMALL_LINES;
}

/** Kapalı adanın tek kısa yazısı; söyleyecek bir şey yoksa boş. */
export function compactSay(approval: { project: string } | null, working: number): string {
  if (approval) return `${approval.project} izin istiyor`;
  return working > 0 ? `${working} oturum çalışıyor` : '';
}

/** Ekranın köşesindeki renk ışığı (views/sade/SadeGlow.svelte): CSS renkleri. */
export interface Glow {
  am: string;
  am2: string;
}
export interface GlowInput {
  agents: readonly Pick<AgentSession, 'status'>[];
  approvals: number;
  meters: readonly Pick<MeterState, 'color'>[];
  /** Açık modun rengi. */
  mode: string | null;
}

/** Ekranın ışığı; Ana sayfa, Mail ve GitHub'da ışık yok. Kapak renkleri lib/cover.ts'den gelir, kapak yoksa vurgu rengi. */
export function glowOf(view: Tab | 'home' | 'search', i: GlowInput): Glow | null {
  const one = (am: string, am2 = am): Glow => ({ am, am2 });
  switch (view) {
    case 'ai':
      if (i.approvals || i.agents.some(a => a.status === 'waiting_approval')) return one('var(--st-approval)');
      return one(i.agents.length && i.agents.every(a => a.status === 'done') ? 'var(--st-done)' : 'var(--st-working)');
    case 'music':
      return one('var(--cover, var(--accent))', 'var(--cover-2, var(--accent))');
    case 'today':
    case 'pc':
      return one('var(--blue)');
    case 'zody':
    case 'more':
      return one('var(--accent)');
    case 'meters': {
      const [a, b] = i.meters.map(m => m.color || 'var(--accent)');
      return one(a ?? 'var(--accent)', b);
    }
    case 'modes':
      return i.mode ? one(i.mode) : one('var(--accent)', 'var(--teal)');
    case 'shelf':
      return one('var(--amber)');
    case 'apps':
      return one('var(--working)');
    case 'search':
      return one('var(--accent-soft)');
    default:
      return null;
  }
}

/** Camın arkası açık renkli mi: ışık orada kısılır, yazı okunur kalsın. Her örnek için bir kez hesaplanır. */
export function brightShot(rgba: ArrayLike<number>): boolean {
  let sum = 0;
  for (let i = 0; i + 3 < rgba.length; i += 4) sum += 0.2126 * rgba[i]! + 0.7152 * rgba[i + 1]! + 0.0722 * rgba[i + 2]!;
  return sum / Math.max(1, rgba.length / 4) > 140;
}

/** "…" kutularının canlı değeri; yalnız depoda hazır olan, yoksa boş. */
export function moreValue(tab: Tab, i: { now: number; meters: MeterState[]; mode: ModeRun | null; shelf: number; github: number }): string {
  const short = (ms: number) => minutesText(Math.max(1, Math.ceil(ms / 60_000)));
  if (tab === 'meters') {
    const m = leadMeter(i.meters);
    return m && m.endsAt !== null ? short(timerLeft(m, i.now)) : '';
  }
  if (tab === 'modes') {
    const left = i.mode && modeLeft(i.mode, i.now);
    return left === null ? '' : short(left);
  }
  const n = tab === 'shelf' ? i.shelf : tab === 'github' ? i.github : 0;
  return n ? String(n) : '';
}

/** Zody'nin hazır cümleleri: basınca yalnız yazı satırına yazılır. Her dildeki karşılığını Zody anlar
 *  (tests/sade.test.ts); modülü kapalı olan gösterilmez. */
export function quickSays(m: Pick<Settings['modules'], 'agenda' | 'today' | 'todos' | 'modes'>): { name: string; text: string }[] {
  const ask = 'Bugün ne var?';
  const focus = '25 dk odaklan';
  return [
    ...(m.agenda ? [{ name: ask, text: ask }] : []),
    ...(todoListOn(m) ? [{ name: 'İş ekle', text: `${'Yapılacak:'} ` }] : []),
    ...(m.modes ? [{ name: focus, text: focus }] : []),
  ];
}

const PAPER: readonly [RegExp, string][] = [
  [/^pdf$/, 'var(--red)'],
  [/^(png|jpe?g|gif|webp|bmp|svg|avif|heic|ico|tiff?)$/, 'var(--working)'],
  [/^(txt|md|docx?|rtf|odt|csv|log)$/, 'var(--teal)'],
];
/** Raftaki kâğıdın uzantısı (en çok dört harf) ve rengi. */
export function paperOf(f: Pick<ShelfItem, 'name' | 'dir'>): { ext: string; color: string } {
  if (f.dir) return { ext: '', color: 'var(--blue)' };
  const dot = f.name.lastIndexOf('.');
  const ext = dot > 0 ? f.name.slice(dot + 1).toLowerCase() : '';
  return { ext: ext.slice(0, 4).toUpperCase(), color: PAPER.find(([re]) => re.test(ext))?.[1] ?? 'var(--text-3)' };
}
