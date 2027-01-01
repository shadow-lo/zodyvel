// Zody sohbetinin durumu ve yürütücüsü. Mesajlar yalnız bellekte durur (uygulama kapanınca silinir).
// Beyin cevabındaki adımlar eylem kaydından geçer: read/safe hemen çalışır, confirm sohbete kart düşer.
// Kartın Onayla/Vazgeç düğmesi tek onay yoludur; yazı (ileride ses) onay veremez (actions.ts).
// Sesle konuş (SES_PLANI S1b): ada sözü `say(text, 'voice')` ile buraya verir; ses kaynaklı eylemler Rust'ta
// okuma dışında her zaman kart ister (`ses_karti`), model beyni turu dış içerik gibi sınırlıdır.

import { decideAction, onPendingActions, pendingActions, requestAction, type ActionOutcome } from './actions';
import { jobsBrain, MAX_MESSAGES, needsVolume, rulesBrain, think, type Brain, type Card, type ChatMessage, type ChatMood, type JobCard, type MergeCard, type Reply, type SaveCard, type WatchCard, type World } from './chat';
import { claudeBrain } from './brain.svelte';
import { call, callOrThrow, inTauri, on } from './ipc';
import { jobRequest, TEMPLATES, type JobChoice, type JobPlan } from './job-match';
import { defaultName, matchSave, quickReport, type RepoStat, type SavedJob } from './small-jobs';
import type { Overview } from './localgit';
import { watchText, type JobEffort, type JobModel, type MergeAsk, type WatchFound } from './jobs';
import { computerTaskHint } from './commands';
import { context, data } from './store.svelte';
import { metersOn, todoListOn, type ControlsState } from './types';

/** Zincir: önce kurallar, sonra iş eşleştirici (J2), en son model beyni (anlaşılmayan cümleler ona gider). */
const brains: Brain[] = [rulesBrain, jobsBrain, claudeBrain];

let nextId = 1;

export const chat = $state({
  messages: [] as ChatMessage[],
  mood: 'idle' as ChatMood,
  busy: false,
  /** Kutuda yazı var ya da odakta: mini ada fare çıkınca kapanmaz. */
  typing: false,
  draft: '',
  /** Son Zody mesajı geldiğinde artar: maskot bir kez "konuşur". */
  spoke: 0,
  /** Son istek bilgisayar kontrolü gibiyse metni: sohbet "Bilgisayarı kullan" kartını önerir (görevi başlatmaz). */
  remoteHint: null as string | null,
});

export const brainLabel = () => brains.map(b => b.label).join(' + ');

/** Mini ada fare çıkınca kapanmasın: yazıyor ya da cevap bekliyor. */
export const chatHolds = () => chat.typing || chat.draft.trim() !== '' || chat.busy;

function push(message: Omit<ChatMessage, 'id' | 'at'>): ChatMessage {
  const full = { ...message, id: nextId++, at: Date.now() };
  chat.messages = [...chat.messages, full].slice(-MAX_MESSAGES);
  return full;
}

function patchCard(id: number, patch: Partial<Card>) {
  chat.messages = chat.messages.map(m => (m.card?.id === id ? { ...m, card: { ...m.card, ...patch } } : m));
}

let moodTimer: ReturnType<typeof setTimeout> | undefined;
function setMood(mood: ChatMood, ms = 0) {
  clearTimeout(moodTimer);
  chat.mood = mood;
  if (ms) moodTimer = setTimeout(() => (chat.mood = 'idle'), ms);
}

async function world(text: string): Promise<World> {
  const ctx = context();
  const m = data.settings.modules;
  let volume: World['volume'];
  if (needsVolume(text)) volume = inTauri ? ((await call<ControlsState>('controls_read'))?.volume ?? null) : { level: 42, muted: false, device: null };
  return {
    now: new Date(),
    agents: ctx.agents,
    approvals: ctx.approvals,
    music: ctx.music,
    today: ctx.today,
    battery: ctx.battery,
    volume,
    modules: { agents: m.agents, music: m.music, today: m.today, todos: todoListOn(m), meters: metersOn(m), system: m.system, modes: m.modes },
    saved: saved.list,
  };
}

// Tarayıcı önizlemesi (pnpm dev): eylem kaydı yok; onaylı eylemler sahte kart, diğerleri "yapıldı".
const DEMO_CONFIRM = new Set(['today.event_add', 'controls.radio', 'today.todo_remove', 'shelf.remove', 'agents.note', 'agents.task', 'startup.set', 'app.open', 'app.close', 'files.copy', 'files.move', 'window.type', 'mail.draft']);
let demoId = 100;
async function request(action: string, args: Record<string, unknown> | undefined, source: string): Promise<ActionOutcome> {
  if (inTauri) return requestAction(action, args, source);
  if (!DEMO_CONFIRM.has(action)) return { status: 'done', result: null };
  const summary = action === 'today.event_add' ? `Takvime etkinlik ekle · Başlık: ${args?.title}, Tarih: ${args?.date}${args?.time ? `, Saat: ${args.time}` : ''}` : action;
  return { status: 'pending', request: { id: ++demoId, action, risk: 'confirm', summary, source, createdMs: Date.now() } };
}

/** Onaylanınca söylenecekler (kart numarasına göre). */
const afterAllow = new Map<number, { text: string; rest: Reply['steps']; source: string }>();

async function run(reply: Reply, source: string) {
  if (reply.job) {
    setMood('happy', 1400);
    push({ from: 'zody', text: reply.text, tone: 'info', job: { plan: reply.job, state: 'waiting', ...(source === 'voice' && { via: 'voice' as const }) } });
    chat.spoke++;
    return;
  }
  const steps = reply.steps ?? [];
  for (let i = 0; i < steps.length; i++) {
    const step = steps[i]!;
    let outcome: ActionOutcome;
    try {
      outcome = await request(step.action, step.args, source);
    } catch (error) {
      setMood('confused', 1600);
      push({ from: 'zody', text: typeof error === 'string' ? error : error instanceof Error ? error.message : 'Olmadı, bir şeyler ters gitti.', tone: 'error' });
      return;
    }
    if (outcome.status === 'denied') {
      setMood('confused', 1600);
      push({ from: 'zody', text: 'Bu işi yapmama izin yok.', tone: 'warn' });
      return;
    }
    if (outcome.status === 'pending') {
      const card: Card = { id: outcome.request.id, summary: outcome.request.summary, state: 'waiting' };
      afterAllow.set(card.id, { text: reply.text, rest: steps.slice(i + 1), source });
      setMood('idle');
      push({ from: 'zody', text: reply.confirmText ?? 'Bunu yapmadan önce onayın lazım:', tone: 'info', card });
      return;
    }
  }
  setMood(reply.mood ?? 'idle', reply.mood && reply.mood !== 'idle' ? 1400 : 0);
  push({ from: 'zody', text: reply.text, tone: reply.tone, chips: reply.chips });
  chat.spoke++;
}

/**
 * AI aracı araç çağrısı onay kartı doğurduysa (brain_ask yalnız metin döner) kartı sohbete koyar; yoksa kart
 * arka uçta bekler ama kullanıcı onu hiç göremez. Sohbette zaten kartı olan istekler atlanır.
 */
async function showToolCards() {
  if (!inTauri) return;
  const list = await pendingActions().catch(() => []);
  const shown = new Set(chat.messages.flatMap(m => (m.card ? [m.card.id] : [])));
  for (const p of list ?? []) {
    if (shown.has(p.id)) continue;
    push({ from: 'zody', text: 'Bunu yapmadan önce onayın lazım:', tone: 'info', card: { id: p.id, summary: p.summary, state: 'waiting' } });
  }
}

/** Kullanıcının sözü (yazı ya da bas-konuş). */
/** Hazır cümleyi yazı satırına koyar; gönderen kullanıcıdır. */
export const putDraft = (text: string) => void (chat.draft = text);

export async function say(text: string, via: 'text' | 'voice' = 'text') {
  const clean = text.trim().slice(0, 500);
  if (!clean || chat.busy) return;
  push({ from: 'me', text: clean, ...(via === 'voice' && { via }) });
  chat.remoteHint = computerTaskHint(clean) ? clean : null;
  if (askSave(clean)) return;
  chat.busy = true;
  setMood('thinking');
  try {
    const reply = await think(brains, { text: clean, via, world: await world(clean) });
    await run(reply, via === 'voice' ? 'voice' : 'zody');
    await showToolCards();
  } finally {
    chat.busy = false;
    if (chat.mood === 'thinking') setMood('idle');
  }
}

/** Kartın düğmesi: yalnız fare ya da klavye (hiçbir zaman ses). */
export async function decide(card: Card, allow: boolean) {
  if (card.state !== 'waiting') return;
  const after = afterAllow.get(card.id);
  afterAllow.delete(card.id);
  if (!allow) {
    if (inTauri) await decideAction(card.id, false).catch(() => {});
    patchCard(card.id, { state: 'denied' });
    push({ from: 'zody', text: 'Tamam, vazgeçtim.' });
    return;
  }
  try {
    if (inTauri) await decideAction(card.id, true);
    patchCard(card.id, { state: 'allowed' });
    if (after) await run({ text: after.text, steps: after.rest, mood: 'happy' }, after.source);
  } catch (error) {
    const note = typeof error === 'string' ? error : 'Bu istek artık geçerli değil.';
    patchCard(card.id, { state: 'failed', note });
    setMood('confused', 1600);
  }
}

function patchJob(messageId: number, patch: Partial<JobCard>) {
  chat.messages = chat.messages.map(m => (m.id === messageId && m.job ? { ...m, job: { ...m.job, ...patch } } : m));
}

/**
 * Başlatma kartının düğmesi (yalnız fare/klavye; yazı ya da ses iş başlatamaz). Başlat işi Defter'e yazıp
 * sıraya koyar. Seviye şablondan gelir (bugün hep Yaz: araç yok); GitHub verisi Rust'ta toplanır ve
 * güvenilmeyen veri bloğu olarak verilir. `choice` null: vazgeç.
 */
export async function decideJob(messageId: number, plan: JobPlan, choice: JobChoice | null) {
  const m = chat.messages.find(x => x.id === messageId);
  if (!m?.job || m.job.state !== 'waiting') return;
  if (!choice) {
    patchJob(messageId, { state: 'cancelled' });
    push({ from: 'zody', text: 'Tamam, başlatmadım.' });
    return;
  }
  try {
    const jobId = inTauri ? await callOrThrow<number>('jobs_start', { req: jobRequest(plan, choice, m.job.via) }) : 1;
    patchJob(messageId, { state: 'started', jobId, choice });
    setMood('happy', 1400);
    push(
      choice.afterReset
        ? { from: 'zody', text: 'Tamam, limitin açılınca başlarım (boş hesap varsa hemen). Bitince haber veririm.', tone: 'ok' }
        : { from: 'zody', text: 'Başladım! Sen işine bak, bitince haber veririm.', tone: 'ok' },
    );
    chat.spoke++;
  } catch (error) {
    patchJob(messageId, { state: 'failed', note: typeof error === 'string' ? error : 'Başlatamadım.' });
    setMood('confused', 1600);
  }
}

// ---- J6 küçük işler ----

/** Kayıtlı işlerim (şifreli dosya Rust'ta; burada yalnız bellekte kopya, olayla tazelenir). */
export const saved = $state({ list: [] as SavedJob[] });

/** Adada bir kez okur ve değişince tazeler. Yoklama yok. */
export function watchSaved(): () => void {
  if (inTauri) void call<SavedJob[]>('jobs_saved_list').then(l => (saved.list = l ?? []));
  return on<SavedJob[]>('jobs-saved-changed', l => (saved.list = l));
}

/**
 * "bunu her pazartesi yap" / "bunu kaydet": sohbetteki son iş kartını kaydetme kartına çevirir. Kaydetmez:
 * yalnız kartın Kaydet düğmesi kaydeder. Cümle kaydetme isteği değilse false (sohbet beyinlere geçer).
 */
function askSave(text: string): boolean {
  const ask = matchSave(text);
  if (!ask) return false;
  const last = [...chat.messages].reverse().find(m => m.job && m.job.state !== 'cancelled')?.job;
  if (!last) {
    push({ from: 'zody', text: 'Hangi işi kaydedeyim? Önce işi söyle (ör. "proje durum raporu hazırla"), sonra "bunu her cuma yap" de.' });
    chat.spoke++;
    return true;
  }
  const tpl = TEMPLATES[last.plan.template];
  const pick = last.choice ?? last.plan.pick ?? { model: tpl.model, effort: tpl.effort };
  const plan: JobPlan = { template: last.plan.template, ask: last.plan.ask, repo: last.choice?.repo ?? last.plan.repo };
  const card: SaveCard = { plan, model: pick.model, effort: pick.effort, when: ask.when, name: ask.name ?? last.plan.saved ?? defaultName(plan, ask.when), state: 'waiting' };
  setMood('happy', 1400);
  push({ from: 'zody', text: 'Bunu kaydedeyim mi? Adıyla çağırman yeter.', tone: 'info', save: card });
  chat.spoke++;
  return true;
}

function patchSave(messageId: number, patch: Partial<SaveCard>) {
  chat.messages = chat.messages.map(m => (m.id === messageId && m.save ? { ...m, save: { ...m.save, ...patch } } : m));
}

/** Kaydetme kartının düğmesi (yalnız fare/klavye). `name` null: vazgeç. */
export async function decideSave(messageId: number, name: string | null) {
  const m = chat.messages.find(x => x.id === messageId);
  if (!m?.save || m.save.state !== 'waiting') return;
  if (name === null) {
    patchSave(messageId, { state: 'cancelled' });
    return;
  }
  const s = m.save;
  const item = { name: name.trim(), template: s.plan.template, ask: s.plan.ask, repo: s.plan.repo, model: s.model, effort: s.effort, when: s.when };
  try {
    if (inTauri) await callOrThrow<number>('jobs_saved_save', { item });
    patchSave(messageId, { state: 'saved', name: item.name });
    setMood('happy', 1400);
    push({ from: 'zody', text: `Kaydettim! "${item.name} çalıştır" demen yeter.`, tone: 'ok' });
    chat.spoke++;
  } catch (error) {
    patchSave(messageId, { state: 'failed', note: typeof error === 'string' ? error : 'Kaydedemedim.' });
    setMood('confused', 1600);
  }
}

/** İş bitti ve sonucunda "Sıradaki adım" var: Zody tek tıklık "yapılacaklara ekle" önerir (Yapılacaklar modülü açıksa). */
export function offerTodo(text: string) {
  if (!todoListOn(data.settings.modules)) return;
  if (chat.messages.some(m => m.todo?.text === text)) return;
  push({ from: 'zody', text: `Sıradaki adım: ${text}`, tone: 'info', todo: { text, state: 'waiting' } });
}

/** Önerilen adımı yapılacaklara ekler (eylem kaydından, onaysız güvenli eylem; Bugün'den geri silinebilir). */
export async function addTodo(messageId: number) {
  const m = chat.messages.find(x => x.id === messageId);
  if (!m?.todo || m.todo.state !== 'waiting') return;
  const text = m.todo.text.slice(0, 120);
  try {
    const out = inTauri ? await requestAction('today.todo_add', { text }, 'zody') : { status: 'done' as const };
    const ok = out.status === 'done';
    chat.messages = chat.messages.map(x => (x.id === messageId && x.todo ? { ...x, todo: { ...x.todo, state: ok ? 'added' : 'failed' } } : x));
  } catch {
    chat.messages = chat.messages.map(x => (x.id === messageId && x.todo ? { ...x, todo: { ...x.todo, state: 'failed' } } : x));
  }
}

/**
 * Durum raporu kartındaki "Hemen kısa rapor": AI'sız, AI aracı limiti harcamaz. Yerel depolar (Depolarım açıksa)
 * ve GitHub sayıları (erişim açıksa); yalnız ad ve sayı. Kart açık kalır (istersen AI'lı raporu da başlatırsın).
 */
export async function quickReportNow() {
  const local = inTauri ? await call<Overview>('git_overview').catch(() => undefined) : undefined;
  const gh = inTauri ? await call<RepoStat[]>('zody_github_repo_stats').catch(() => undefined) : undefined;
  const r = quickReport(local?.git ? local.repos : null, gh ?? null, new Date());
  setMood('happy', 1400);
  push({ from: 'zody', text: 'Kısa durum raporu (AI\'sız):', tone: 'info', lines: r.lines });
  if (r.next) offerTodo(r.next);
  chat.spoke++;
}

function patchMerge(messageId: number, patch: Partial<MergeCard>) {
  chat.messages = chat.messages.map(m => (m.id === messageId && m.merge ? { ...m, merge: { ...m.merge, ...patch } } : m));
}

/** N1: nöbet bir şey buldu (ya da ilk kez forkları tanıdı) → Zody sohbete yazar. Ağ, AI yok. */
export function watchFound(f: WatchFound) {
  const { text, ask, lines } = watchText(f);
  if (!text) return;
  // Bekleyen eski soru varsa düşer (Rust yalnız son bakışın listesini tutar).
  chat.messages = chat.messages.map(m => (m.watch?.state === 'waiting' ? { ...m, watch: { state: 'later' } } : m));
  setMood('happy', 1400);
  push({ from: 'zody', text, tone: f.extra?.ciRed.length ? 'warn' : 'info', ...(lines.length ? { lines } : {}), ...(ask ? { watch: { state: 'waiting' as const } } : {}) });
  chat.spoke++;
}

function patchWatch(messageId: number, watch: WatchCard) {
  chat.messages = chat.messages.map(m => (m.id === messageId && m.watch ? { ...m, watch } : m));
}

/** N2: nöbet sorusunda İncele / Sonra. Fork listesi Rust'ta; buradan yalnız "başla" gider. */
export async function decideWatch(messageId: number, review: boolean) {
  const m = chat.messages.find(x => x.id === messageId);
  if (m?.watch?.state !== 'waiting') return;
  if (!review) {
    patchWatch(messageId, { state: 'later' });
    push({ from: 'zody', text: 'Tamam, dokunmadım. İstersen sonra "forklarımı tara" de.' });
    return;
  }
  try {
    const jobId = inTauri ? await callOrThrow<number>('zody_watch_review') : 1;
    patchWatch(messageId, { state: 'started', jobId });
    setMood('happy', 1400);
    push({ from: 'zody', text: 'Başladım! Yalnız yeni forklara bakıyorum; bitince haber veririm.', tone: 'ok' });
    chat.spoke++;
  } catch (error) {
    patchWatch(messageId, { state: 'failed', note: typeof error === 'string' ? error : 'Başlatamadım.' });
    setMood('confused', 1600);
  }
}

/** J5: Defter'deki "Projeye ekle" → sohbete onay kartı. Aynı seçim için bekleyen kart varsa yenisi açılmaz. */
export function askMerge(ask: MergeAsk) {
  const key = (a: MergeAsk) => `${a.source}|${a.folder}|${a.forks.map(f => f.name).join(',')}`;
  if (chat.messages.some(m => m.merge?.state === 'waiting' && key(m.merge.ask) === key(ask))) return;
  const risky = ask.forks.some(f => f.risk === 'tehlikeli');
  setMood(risky ? 'idle' : 'happy', 1400);
  push({
    from: 'zody',
    text: risky ? 'Seçtiklerinden biri tehlikeli işaretli. Yine de ayrı bir dalda hazırlayayım mı?' : `Şu forkları ${ask.base} projesine ayrı bir dalda hazırlayayım mı?`,
    tone: risky ? 'warn' : 'info',
    merge: { ask, state: 'waiting' },
  });
  chat.spoke++;
}

export async function decideMerge(messageId: number, choice: { model: JobModel; effort: JobEffort; dangerOk: boolean } | null) {
  const m = chat.messages.find(x => x.id === messageId);
  if (!m?.merge || m.merge.state !== 'waiting') return;
  if (!choice) {
    patchMerge(messageId, { state: 'cancelled' });
    push({ from: 'zody', text: 'Tamam, hiçbir şeye dokunmadım.' });
    return;
  }
  const { ask } = m.merge;
  try {
    const jobId = inTauri
      ? await callOrThrow<number>('jobs_merge_start', { req: { source: ask.source, forks: ask.forks.map(f => f.name), folder: ask.folder, model: choice.model, effort: choice.effort, dangerOk: choice.dangerOk } })
      : 1;
    patchMerge(messageId, { state: 'started', jobId });
    setMood('happy', 1400);
    push({ from: 'zody', text: 'Başladım! Ana dalına dokunmuyorum; dal hazır olunca haber veririm.', tone: 'ok' });
    chat.spoke++;
  } catch (error) {
    patchMerge(messageId, { state: 'failed', note: typeof error === 'string' ? error : 'Başlatamadım.' });
    setMood('confused', 1600);
  }
}

export function clearChat() {
  chat.messages = [];
  chat.remoteHint = null;
  afterAllow.clear();
  setMood('idle');
}

/** Bekleyen kartın süresi dolarsa (2 dk) kart "süresi doldu" olur. Zody sohbeti kapanınca geçmiş bellekten
 *  silinir (denetim D2). */
export function watchChat(): () => void {
  const stops = [
    onPendingActions(list => {
      const live = new Set(list.map(p => p.id));
      for (const m of chat.messages) if (m.card?.state === 'waiting' && !live.has(m.card.id)) patchCard(m.card.id, { state: 'expired' });
    }),
    on<{ features: { zodyChat: boolean } }>('settings://changed', next => {
      if (!next.features.zodyChat && chat.messages.length > 0) clearChat();
    }),
  ];
  return () => stops.forEach(stop => stop());
}
