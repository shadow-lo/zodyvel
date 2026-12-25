// Çentik bildirimi: ada kapalıyken önemli bir olay olursa ince şerit, durumu anlatan Zody ve kısa bir
// yazıyla küçük bir habere dönüşür ("Onay bekleniyor"). Üzerine gelince ya da tıklayınca ilgili bölüm
// açılır. Onay/soru istek bitene kadar durur; bir ajanın işi bitince ya da hata verince birkaç saniyelik
// kısa bildirim çıkar. Saf fonksiyonlar: hangi olayın gösterileceğini seçer; çizim parts/Notch.svelte'de.
// Zamanlayıcı dolunca "Zamanlayıcı doldu", takvimdeki bir etkinliğin saati gelince etkinliğin adı (sesleri
// Rust çalar); ikisi de Bugün bölümü görülene kadar durur.
// Sustur kısayoluna basılınca "Sesler kapalı/açık" kısa notu (en düşük öncelik).
// Akıllı uyarılar (Ayarlar → Özellikler, her biri ayrı anahtar): "Bitti" bildiriminde tur süresi ve
// değişen dosya sayısı; uzun bekleyen onay ya da yanıt için bir kez hatırlatma. Pil notları da kısa not
// olarak gösterilir (şarja takıldı, pilden çalışıyor, pil azaldı).

import { openJobs, openText } from './agent-hold';
import { duration, toolName } from './format';
import { saidLine } from './said';
import { lateLine, pick, TONE } from './tone';
import type { Tab } from './island-machine';
import { focusStepText, minutesText } from './today';
import type { AgentSession, AgentStatus, ApprovalRequest, Battery, EventDue, FocusStep, MeterDone, ModeDone, ModeIcon, ZodyMood } from './types';

export interface Notice {
  /** Değişince geliş animasyonu yeniden oynar. */
  key: string;
  mood: ZodyMood;
  title: string;
  detail: string;
  /** Üzerine gelince/tıklayınca açılacak bölüm. */
  tab: Tab;
  /** Aynı anda bekleyen diğer istekler. */
  more: number;
  /** Tıklayınca ayrıntıda açılacak oturum ve sekmesi ("Bitti · 4 dosya" → o oturumun Değişenler'i). */
  open?: { session: string; section: 'changed' | null };
  /** Bitiş bildirimi (Faz 4–5a): Zodymetre doldu ya da mod bitti; büyük çizilir, düğmeleri vardır. */
  finish?: Finish;
  /** F2: küçültülmüş bekleyen sonuç (live.ts heldView); fareyle gelince Uygula/Vazgeç kartı açılır. */
  held?: boolean;
  /** Tuşa basınca çıkan anlık not (ses kapalı, pencere yok): kartta düğmesi olmaz. */
  quick?: boolean;
  /** Windows bildirimi (win-notes.ts): hangi uygulamadan geldiği ve açılacak bildirimin kimliği. */
  win?: { id: number; app: string; aumid: string };
  /** Bir AI oturumundan (İş bitiren kart): proje, kısa bilgi ("14 dk · 3 dosya") ve ne olduğu; kart bunları yazar. */
  ai?: { session: string; project: string; meta: string; said: string };
  /** Küçültülmüş (ya da Rahatsız etme'de bekleyen) onay isteği: hapta "proje bekliyor" ve kalan süre yazar. */
  small?: { id: string; until: number | null };
  /** Otomatik modun engellediği işlemler (2B): hapta "1 işlem engellendi", basınca listeli kart. */
  denied?: { session: string };
}

/** Bitiş: Zodymetre (+5 dk / Yeniden / Tamam; adı ve bugünkü turu) ya da mod (kapattığı uygulamaları
 * yeniden aç / 5 dk mola / Tamam), rengi kaynağından. */
export type Finish =
  | { kind: 'meter'; minutes: number; meterId: number | null; name: string; color: string; rounds: number; totalMs: number }
  | { kind: 'mode'; minutes: number; modeId: string; name: string; color: string; icon: ModeIcon; reopen: string[] }
  | { kind: 'result'; held: HeldResult }
  /** Su ve mola (water.ts): "İçtim" bardağı sayar, `drank` iken dolan bardak, teşekkür ve "Geri al" görünür.
   * `pace`: şu ana kadar içilmiş olması iyi olan pay (0..1, bardaktaki çizgi). */
  | { kind: 'water'; glasses: number; goal: number; drank: boolean; pace: number };

/** Bitiş düğmeleri: Zodymetre 'add' (+5 dk) / 'again'; mod 'reopen' / 'break' (5 dk mola); 'ok' kapat.
 * Bekleyen sonuç (F2): 'apply' (Uygula: işlendi say) / 'dismiss' (Vazgeç: yalnız bildirimi kapat).
 * Su (water.ts): 'drink' (İçtim: bardak +1) / 'later' (15 dk sonra yeniden sor) / 'undo' (az önce sayılan bardağı geri al). */
export type FinishAction = 'add' | 'again' | 'reopen' | 'break' | 'ok' | 'apply' | 'dismiss' | 'drink' | 'later' | 'undo';

/** Faz 5 F2 (Özellikler › Sonuç bekler): dosya değiştiren bir tur bitince bildirim süre dolunca kaybolmaz,
 * Uygula ya da Vazgeç denene kadar çentikte bekler. Zamanlayıcı yok; yalnız bu listede durur. Zodyvel
 * dosyalara dokunmaz (geri alma yetkisi yok): iki düğme de yalnız bildirimi kapatır. */
export interface HeldResult {
  key: string;
  session: string;
  tool: AgentSession['tool'];
  project: string;
  turnMs: number | null;
  files: number;
  open?: number;
  said?: string;
}

/** Çentikte sırayla gösterilen en çok bekleyen sonuç; fazlası Gün sekmesinde liste. */
export const MAX_HELD = 3;
/** Bellekte tutulan en çok bekleyen sonuç (en eskiler düşer). */
export const HELD_CAP = 20;

/** Bitti olayı bekleyen sonuç olur mu: özellik açık ve turda dosya değişti. */
export const holdsResult = (e: AgentEvent, on: boolean) => on && e.kind === 'done' && e.files > 0;

/** Yeni bekleyen sonuç: aynı oturumun eskisi düşer (son tur geçerli), sıra korunur, en çok HELD_CAP. */
export function pushHeld(list: readonly HeldResult[], e: AgentEvent): HeldResult[] {
  const next = [...list.filter(h => h.session !== e.session), { key: e.key, session: e.session, tool: e.tool, project: e.project, turnMs: e.turnMs, files: e.files, ...(e.open && { open: e.open }), ...(e.said && { said: e.said }) }];
  return next.slice(-HELD_CAP);
}

/** Bekleyen sonucun bildirim yazısı: geniş kartta "Bitti · 4 dk 12 sn · bekliyor", küçük hapta proje + dosya. */
export function heldText(h: HeldResult): { title: string; detail: string; short: string } {
  return {
    title: h.turnMs !== null ? `Bitti · ${duration(h.turnMs)} · bekliyor` : 'Bitti · bekliyor',
    detail: `${toolName(h.tool)} · ${h.project} · ${h.files} dosya değişti${h.open ? ` · ${openText(h.open)}` : ''}`,
    short: `${h.project} · ${h.files} dosya`,
  };
}

/** Kısa süreli olay: bir ajan işini bitirdi ya da hata verdi. */
export interface AgentEvent {
  key: string;
  /** Oturum kimliği (bildirime tıklayınca bu oturum açılır). */
  session: string;
  kind: 'done' | 'error';
  tool: AgentSession['tool'];
  project: string;
  /** Turun süresi (ms); bilinmiyorsa null. */
  turnMs: number | null;
  /** Turda değişen farklı dosya sayısı. */
  files: number;
  /** Tur bittiği hâlde açık kalan iş sayısı (geliştirme sunucusu gibi); yoksa yazılmaz. */
  open?: number;
  /** Ne olduğu: biten turda ajanın son cevabının ilk cümlesi, hatada hatanın adı. Yalnız bellekte. */
  said?: string;
}

/** Bekleme hatırlatması: oturum uzun süredir kullanıcının yanıtını bekliyor (onay isteği dışında). */
export interface Reminder {
  key: string;
  session: string;
  tool: AgentSession['tool'];
  project: string;
  minutes: number;
}

/** Kısa not (ör. sustur kısayolu); hazır bir bildirim gibi gösterilir. */
export type Toast = Omit<Notice, 'more'>;

/** Kısa bildirimin ekranda kalma süresi. */
/** Bitti/hata olayının en uzun kalışı; çentikte asıl süreyi notice-queue.ts HOLD_MS belirler (fareyle bakılırsa uzar). */
export const FLASH_MS = 30_000;

const MINUTE = 60_000;

export interface NoticeInput {
  approvals: ApprovalRequest[];
  /** Son kısa olay (FLASH_MS sonra kaldırılır). */
  flash?: AgentEvent | null;
  /** Az önce dolan Zodymetre (`meter`) ya da açık modda biten odak aşaması (`focus`). */
  timerDone?: { key: number; minutes: number; meter?: MeterDone; focus?: FocusStep } | null;
  /** Az önce biten mod (Mod Bitişi). */
  modeDone?: (ModeDone & { key: number }) | null;
  /** Saati gelen etkinlik. */
  eventDue?: EventDue | null;
  /** Kısa not (birkaç saniye sonra kaldırılır). */
  toast?: Toast | null;
  /** "Bitti" bildiriminde tur süresi ve dosya sayısı (Özellikler → Bitti özeti). */
  doneSummary?: boolean;
  /** Bu kadar dakikadır bekleyen onayın başlığı "N dk'dır onay bekliyor" olur; null: kapalı. */
  lateAfterMin?: number | null;
  /** Hesap anı (bekleme süresi için). */
  now?: number;
  /** Uzun süredir yanıt bekleyen oturumun hatırlatması (birkaç saniye). */
  reminder?: Reminder | null;
  /** Uygula/Vazgeç bekleyen sonuçlar (F2); ilki gösterilir. */
  held?: readonly HeldResult[];
  /** Z8: başlıklar Zody'nin sıcak cümleleriyle (tone.ts); olgular alt satırda. */
  warm?: boolean;
}

/**
 * Durumu bitti/hata'ya yeni geçen oturumlar. Önceki durumu bilinmeyen oturum (ilk yükleme, yeni
 * oturum) olay üretmez: Zodyvel açılınca eski bitmiş oturumlar için bildirim yağmaz.
 */
/** Durdurulan turun adım yazısı (Rust State::stopped ve uzaktan oturumda kullanıcı kesince). */
export const STOPPED = 'Durduruldu';

export function agentEvents(previous: ReadonlyMap<string, AgentStatus>, agents: AgentSession[], now: number): AgentEvent[] {
  return agents
    .filter(a => {
      const before = previous.get(a.id);
      // Kullanıcının durdurduğu tur (mini AI › Durdur, "Durduruldu") bitti bildirimi ve sesi çıkarmaz.
      if (a.step === STOPPED) return false;
      return before !== undefined && before !== a.status && (a.status === 'done' || a.status === 'error');
    })
    .map(a => ({
      key: `${a.id}:${a.status}:${now}`,
      session: a.id,
      kind: a.status as AgentEvent['kind'],
      tool: a.tool,
      project: a.project,
      turnMs: a.turnStartedAt !== null && a.turnEndedAt !== null && a.turnEndedAt >= a.turnStartedAt ? a.turnEndedAt - a.turnStartedAt : null,
      files: a.turnFiles,
      ...(a.status === 'done' && openJobs(a).length > 0 && { open: openJobs(a).length }),
      said: (a.status === 'done' ? saidLine(a.lastReply) : saidLine(a.step)) || undefined,
    }));
}

/**
 * Hatırlatılacak oturum: `minutes` dakikadır yanıtını bekleyen ilk oturum (onay isteği olanlar
 * noticeFor'da başlıkla hatırlatılır). Her bekleme bir kez hatırlatılır: `reminded` anahtarları oturum +
 * beklemenin başladığı an. Örnek oturumlar hatırlatılmaz.
 */
export function dueReminder(agents: AgentSession[], now: number, minutes: number, reminded: ReadonlySet<string>): Reminder | null {
  for (const a of agents) {
    if (a.status !== 'waiting_input' || a.demo) continue;
    const waited = now - a.statusSince;
    const key = `${a.id}:${a.statusSince}`;
    if (waited < minutes * MINUTE || reminded.has(key)) continue;
    return { key, session: a.id, tool: a.tool, project: a.project, minutes: Math.floor(waited / MINUTE) };
  }
  return null;
}

/** Pil notu: şarja takıldı ya da çıkarıldı, pil %20 / %10'un altına indi. İlk okuma (önceki yok) not üretmez. */
export function batteryNote(before: Battery | null, after: Battery | null, now: number): Toast | null {
  if (!before || !after) return null;
  const key = `battery:${now}`;
  const left = after.minutesLeft !== null ? ` · yaklaşık ${duration(after.minutesLeft * MINUTE)}` : '';
  if (!before.plugged && after.plugged) return { key, mood: 'done', title: 'Şarj oluyor', detail: `Pil %${after.percent}`, tab: 'pc' };
  if (before.plugged && !after.plugged) return { key, mood: 'idle', title: 'Pilden çalışıyor', detail: `Pil %${after.percent}${left}`, tab: 'pc' };
  if (after.plugged) return null;
  const limits = [
    [10, 'error', 'Pil çok azaldı'],
    [20, 'attention', 'Pil azaldı'],
  ] as const;
  for (const [limit, mood, title] of limits) {
    if (after.percent <= limit && before.percent > limit) return { key, mood, title, detail: `%${after.percent} · şarja tak${left}`, tab: 'pc' };
  }
  return null;
}

/**
 * Güncelleme notu: kayıtlı önceki sürüm varsa ve şimdiki sürümden farklıysa "0.x.y'ye güncellendi" kısa notu.
 * Önceki sürüm boşsa (yeni kurulum ya da bu özellikten önceki ayar dosyası) not yok; yalnız sürüm kaydedilir.
 */
export function updateNote(previous: string, current: string, now: number): Toast | null {
  if (!previous || !current || previous === current) return null;
  return { key: `updated:${current}:${now}`, mood: 'done', title: `${current}'ye güncellendi`, detail: `Önceki sürüm ${previous}`, tab: 'pc' };
}

/** Bitti/hata bildiriminin yazısı; özet açıksa tur süresi ve değişen dosya sayısı da yazılır. */
function flashText(flash: AgentEvent, summary: boolean, warm = false): { title: string; detail: string } {
  const base = `${toolName(flash.tool)} · ${flash.project}`;
  if (warm) {
    const title = pick(flash.key, flash.kind === 'done' ? TONE.done : TONE.error);
    if (!summary) return { title, detail: base };
    const parts = [base, flash.turnMs !== null ? duration(flash.turnMs) : '', flash.files > 0 ? `${flash.files} dosya` : ''];
    return { title, detail: parts.filter(Boolean).join(' · ') };
  }
  const title = flash.kind === 'done' ? 'Bitti' : 'Hata verdi';
  if (!summary) return { title, detail: base };
  return {
    title: flash.turnMs !== null ? `${title} · ${duration(flash.turnMs)}` : title,
    detail: flash.files > 0 ? `${base} · ${flash.files} dosya` : base,
  };
}

/** Gösterilecek bildirim; yoksa null (çentik siyah şerit kalır). Öncelik: bekleyen istek > gelen etkinlik
 * > Bitiş kartı (Zodymetre/mod) > kısa olay (bitti/hata) > odak aşaması notu > bekleme hatırlatması > kısa
 * not; istekler arasında adadan karar verilebilen öne çıkar. "Bitti" düşük öncelikli notların arkasında
 * beklemez, onları iter (Faz 7.2). */
export function noticeFor({
  approvals,
  flash = null,
  timerDone = null,
  modeDone = null,
  eventDue = null,
  toast = null,
  doneSummary = false,
  lateAfterMin = null,
  now = Date.now(),
  reminder = null,
  held = [],
  warm = false,
}: NoticeInput): Notice | null {
  const first = approvals.find(r => r.actionable) ?? approvals[0];
  if (!first && eventDue) {
    return {
      key: `event:${eventDue.key}`,
      mood: 'attention',
      title: eventDue.title,
      // Ajanda planı (Faz 5b): "5 dk önce" haberinde başlama saati; eski etkinlikte tam saat.
      detail: eventDue.lead ? `${eventDue.time}'da başlıyor · ${eventDue.lead} dk kaldı` : `Plan · ${eventDue.time}`,
      tab: 'agenda',
      more: eventDue.more,
    };
  }
  if (!first && timerDone && !timerDone.focus) {
    const m = timerDone.meter;
    const name = m?.name || 'Zodymetre';
    return {
      key: `timer:${timerDone.key}`,
      mood: 'done',
      title: `${name} bitti · ${timerDone.minutes} dk`,
      detail: m && m.rounds > 1 ? `Bugün ${m.rounds}. tur · toplam ${minutesText(Math.round(m.totalMs / 60_000))}` : 'Süre doldu',
      tab: 'today',
      more: 0,
      finish: { kind: 'meter', minutes: timerDone.minutes, meterId: m?.id ?? null, name, color: m?.color ?? '', rounds: m?.rounds ?? 1, totalMs: m?.totalMs ?? timerDone.minutes * 60_000 },
    };
  }
  if (!first && modeDone) {
    const apps = modeDone.reopen;
    return {
      key: `mode:${modeDone.key}`,
      mood: 'done',
      title: `${modeDone.name} modu bitti · ${minutesText(Math.max(1, modeDone.minutes))}`,
      detail: apps.length ? `${apps.join(', ')} kapatılmıştı, yeniden açılsın mı?` : 'Bitti, iyi iş.',
      tab: 'modes',
      more: 0,
      finish: { kind: 'mode', minutes: modeDone.minutes, modeId: modeDone.id, name: modeDone.name, color: modeDone.color, icon: modeDone.icon, reopen: apps },
    };
  }
  if (!first && flash) {
    // Yazıda dosya sayısı görünüyorsa tıklayınca o oturumun Değişenler sekmesi açılır.
    const section = doneSummary && flash.files > 0 ? 'changed' : null;
    const facts = doneSummary ? [flash.turnMs !== null ? duration(flash.turnMs) : '', flash.files > 0 ? `${flash.files} dosya` : ''].filter(Boolean) : [];
    const meta = [facts.length ? facts.join(' · ') : toolName(flash.tool), openText(flash.open ?? 0)].filter(Boolean).join(' · ');
    return {
      key: flash.key,
      mood: flash.kind,
      ...flashText(flash, doneSummary, warm),
      tab: 'ai',
      more: 0,
      open: { session: flash.session, section },
      ai: { session: flash.session, project: flash.project, meta, said: flash.said ?? '' },
    };
  }
  // Bekleyen sonuç (F2): Bitiş gibi kalır, kısa olaylar onu iter ama silmez.
  const h = held[0];
  if (!first && h) {
    const text = heldText(h);
    const title = h.said || (warm ? pick(h.key, TONE.held) : text.title);
    const detail = (warm || h.said) && h.turnMs !== null ? `${text.detail} · ${duration(h.turnMs)}` : text.detail;
    return { key: `held:${h.key}`, mood: 'done', title, detail, tab: 'ai', more: Math.min(held.length, MAX_HELD) - 1, open: { session: h.session, section: 'changed' }, finish: { kind: 'result', held: h } };
  }
  // Modun içinde odak aşaması bitti: sıradaki kendiliğinden başladı, kısa not yeter (söner).
  if (!first && timerDone?.focus) {
    return { key: `timer:${timerDone.key}`, mood: 'done', ...focusStepText(timerDone.focus), tab: 'modes', more: 0 };
  }
  if (!first && reminder) {
    return {
      key: `remind:${reminder.key}`,
      mood: 'attention',
      title: warm ? `${reminder.minutes} dk oldu, yanıtını bekliyor` : `${reminder.minutes} dk'dır yanıtını bekliyor`,
      detail: `${toolName(reminder.tool)} · ${reminder.project}`,
      tab: 'ai',
      more: 0,
      open: { session: reminder.session, section: null },
      ai: { session: reminder.session, project: reminder.project, meta: toolName(reminder.tool), said: '' },
    };
  }
  if (!first) return toast ? { ...toast, more: 0 } : null;
  // Uzun bekleyen istek: başlık bekleme süresini söyler. Eşik aşılınca anahtar değişir ve geliş animasyonu
  // bir kez daha oynar (hatırlatma); sonraki dakikalarda yalnız sayı değişir.
  const waited = Math.floor((now - first.createdAt) / MINUTE);
  const late = lateAfterMin !== null && waited >= lateAfterMin;
  const title = warm && first.actionable
    ? late
      ? lateLine(waited, first.kind === 'question')
      : pick(first.id, first.kind === 'question' ? TONE.question : first.kind === 'plan' ? TONE.plan : TONE.permission)
    : late
    ? `${waited} dk'dır ${first.kind === 'question' ? 'cevap' : 'onay'} bekliyor`
    : !first.actionable
      ? 'Araçta onay bekliyor'
      : first.kind === 'question'
        ? 'Soru soruyor'
        : first.kind === 'plan'
          ? 'Planını sundu'
          : 'Onay bekleniyor';
  return {
    key: late ? `${first.id}:late` : first.id,
    mood: 'attention',
    title,
    detail: `${toolName(first.tool)} · ${first.project}`,
    tab: 'ai',
    more: approvals.length - 1,
  };
}
