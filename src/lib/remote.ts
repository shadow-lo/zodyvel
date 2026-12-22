// Uzaktan Kontrol (Faz 14b): Rust'tan gelen durum, onay kartı ve çentik görünümü için saf yardımcılar.
// Rust: src-tauri/src/remote (14a + ui.rs). Karar notları md/faz14-notlar.md, eskiz design/uzaktan-kontrol.html.

export type RemoteEnd = 'done' | 'user' | 'time' | 'steps' | 'blocked' | 'timeout' | 'emergency' | 'error';

/** `remote://state` olayı ve `remote_state` komutu (Rust `remote::Durum`). */
export interface RemoteState {
  active: boolean;
  state: '' | 'running' | 'paused' | 'ended';
  pauseReason: 'input' | 'app' | 'card' | null;
  pauseDetail: string | null;
  step: number;
  stepLimit: number;
  remainingMs: number;
  limitMs: number;
  allowed: string[];
  end: RemoteEnd | null;
  endDetail: string | null;
}

/** `remote_info` komutu: görev başlatılabilir mi ve sınır aralıkları (Rust `ui::Bilgi`). */
export interface RemoteInfo {
  enabled: boolean;
  experimental: boolean;
  level: 'closed' | 'low' | 'mid';
  minMinutes: number;
  maxMinutes: number;
  minSteps: number;
  maxSteps: number;
}

export interface RemoteCandidate {
  exe: string;
  title: string;
}

/** Girdi duraklaması cevapsız kalırsa görev bu kadar sonra biter (Rust limits::DURAKLAMA_ZAMAN_ASIMI_MS). */
export const PAUSE_TIMEOUT_MS = 30_000;
/** Bitiş kartının çentikte kalış süresi (fare üstündeyse kapanmaz). */
export const END_HOLD_MS = 6_000;
/** Onay kartı cevapsız kalırsa kendiliğinden kapanır (eskiz: "0:45 · cevap yoksa iptal"). */
export const CARD_TIMEOUT_S = 45;

/** 125 sn → "2:05". */
export function clock(ms: number): string {
  const total = Math.max(0, Math.floor(ms / 1000));
  return `${Math.floor(total / 60)}:${String(total % 60).padStart(2, '0')}`;
}

export type RemoteTone = 'violet' | 'amber' | 'green' | 'gray' | 'red';
export type RemoteKind = 'running' | 'input' | 'app' | 'card' | 'ended';
export type ZodyFace = 'working' | 'attention' | 'done' | 'error' | 'idle';

export interface RemoteView {
  kind: RemoteKind;
  tone: RemoteTone;
  face: ZodyFace;
  title: string;
  detail: string;
  /** Çentikte yan etiket (ör. "Bitti", "Sınır doldu"). */
  tag: string;
  /** Geçen süre (ms): çalışırken sayaç, duraklamada donar. */
  elapsedMs: number;
  step: number;
  stepLimit: number;
  /** Duraklamada cevap için kalan ms (yalnız girdi duraklaması; diğerleri kart bekler ama 30 sn sonra biter). */
  answerMs: number | null;
}

const ENDS: Record<RemoteEnd, { title: string; tag: string; tone: RemoteTone; face: ZodyFace }> = {
  done: { title: 'Görev bitti', tag: 'Bitti', tone: 'green', face: 'done' },
  user: { title: 'Görevi durdurdun', tag: 'Durduruldu', tone: 'gray', face: 'idle' },
  emergency: { title: 'Acil durdurma', tag: 'Durduruldu', tone: 'gray', face: 'idle' },
  timeout: { title: 'Cevap gelmedi, durdum', tag: 'Durduruldu', tone: 'gray', face: 'idle' },
  time: { title: 'Süre doldu', tag: 'Sınır doldu', tone: 'amber', face: 'attention' },
  steps: { title: 'Sınıra geldim', tag: 'Sınır doldu', tone: 'amber', face: 'attention' },
  blocked: { title: 'Güvenlik için durdum', tag: 'Engellendi', tone: 'red', face: 'error' },
  error: { title: 'Zody cevap veremedi', tag: 'Hata', tone: 'red', face: 'error' },
};

/** Durumdan çentik görünümü. `receivedMs`: durumun geldiği an, `now`: şimdi (yalnız sayaçlar için). `shown`: bitiş kartı hâlâ açık mı. */
export function remoteView(s: RemoteState | null, shown: boolean, now: number, receivedMs: number): RemoteView | null {
  if (!s || !s.active) return null;
  const since = Math.max(0, now - receivedMs);
  const base = { step: s.step, stepLimit: s.stepLimit, answerMs: null as number | null };
  if (s.state === 'ended') {
    if (!shown || !s.end) return null;
    const e = ENDS[s.end];
    const used = Math.max(0, s.limitMs - s.remainingMs);
    const meta = `${clock(used)} · ${s.step} adım`;
    const detail = s.endDetail ? `${s.endDetail} · ${meta}` : meta;
    return { kind: 'ended', tone: e.tone, face: e.face, title: e.title, tag: e.tag, detail, elapsedMs: used, ...base };
  }
  if (s.state === 'paused') {
    // Duraklamada süre durur: kalan zaman olay anındaki değerdir.
    const used = Math.max(0, s.limitMs - s.remainingMs);
    const common = { tone: 'amber' as const, face: 'attention' as const, elapsedMs: used, ...base };
    if (s.pauseReason === 'app') {
      return { kind: 'app', ...common, title: 'Başka bir uygulama gerekiyor', detail: `${s.pauseDetail ?? 'bilinmeyen'} izinli listede yok · adım ${s.step} / ${s.stepLimit}`, tag: 'Onay bekliyor', answerMs: Math.max(0, PAUSE_TIMEOUT_MS - since) };
    }
    if (s.pauseReason === 'card') {
      return { kind: 'card', ...common, title: 'Hassas bir ekran açık', detail: `“${s.pauseDetail ?? ''}” geçen bir ekran · adım ${s.step} / ${s.stepLimit}`, tag: 'Onay bekliyor', answerMs: Math.max(0, PAUSE_TIMEOUT_MS - since) };
    }
    return { kind: 'input', ...common, title: 'Fareyi oynattın, durdum. Devam edeyim mi?', detail: `Adım ${s.step} / ${s.stepLimit} · süre ${clock(used)}'de durdu`, tag: 'Duraklatıldı', answerMs: Math.max(0, PAUSE_TIMEOUT_MS - since) };
  }
  // Çalışıyor: geçen süre olay anındaki değere şimdiye kadar geçen süre eklenir (Rust yalnız olayda bildirir).
  const used = Math.min(s.limitMs, Math.max(0, s.limitMs - s.remainingMs) + since);
  return { kind: 'running', tone: 'violet', face: 'working', title: 'Zody kontrolde', detail: `${s.step} / ${s.stepLimit}`, tag: '', elapsedMs: used, ...base };
}

/** Çentik kutusunun boyu (mantıksal piksel): çalışırken ince hap, duraklama/bitişte düğmeli kart. */
export function remoteSize(v: RemoteView): { w: number; h: number } {
  return v.kind === 'running' ? { w: 330, h: 36 } : { w: 470, h: v.kind === 'ended' ? 112 : 124 };
}

/** Onay kartındaki sınır seçenekleri: yalnız aşağı (üst sınır info'dan gelir). */
export function minuteOptions(info: Pick<RemoteInfo, 'minMinutes' | 'maxMinutes'>): number[] {
  const out: number[] = [];
  for (let m = info.maxMinutes; m >= info.minMinutes; m -= m > 5 ? 5 : 1) out.push(m);
  return out;
}

export function stepOptions(info: Pick<RemoteInfo, 'minSteps' | 'maxSteps'>): number[] {
  const out: number[] = [];
  for (let n = info.maxSteps; n >= info.minSteps; n -= 10) out.push(n);
  return out;
}

/** Görev metni: Rust ile aynı kural (tek satır, 300 karakter). */
export function cleanTask(raw: string): string {
  return raw.split(/\s+/).filter(Boolean).join(' ').slice(0, 300);
}

/** Görev başlatılabilir mi: metin dolu, en az bir uygulama seçili, Uzaktan Kontrol kullanılabilir. */
export function canStart(task: string, chosen: string[], info: Pick<RemoteInfo, 'enabled'> | null): boolean {
  return !!info?.enabled && cleanTask(task) !== '' && chosen.length > 0;
}

/** Çipten uygulama çıkarılabilir mi (en az biri kalır, K5). */
export const canRemove = (chosen: string[]): boolean => chosen.length > 1;

/** Başlangıçta yalnız ön plandaki (ilk aday) uygulama seçili; aday yoksa boş (14c M4). */
export const defaultChosen = (candidates: RemoteCandidate[]): string[] => (candidates[0] ? [candidates[0].exe] : []);

/** Aday listesi yenilenince seçim: kapanan uygulamalar düşer, yeni açılanlar seçili gelmez (K5); hiç seçili kalmazsa ön plandaki aday seçilir. */
export function refreshChosen(chosen: string[], candidates: RemoteCandidate[]): string[] {
  const kept = chosen.filter(e => candidates.some(c => c.exe === e));
  return kept.length > 0 ? kept : defaultChosen(candidates);
}

/** Çipi aç/kapa: yalnız adaylar arasından; en az bir seçili kalır, adaylar dışına ekleme yok (K5, 14c M4). */
export function toggleChosen(chosen: string[], exe: string, candidates: RemoteCandidate[]): string[] {
  if (chosen.includes(exe)) return canRemove(chosen) ? chosen.filter(e => e !== exe) : chosen;
  return candidates.some(c => c.exe === exe) ? [...chosen, exe] : chosen;
}

const COMPUTER_HINTS = [
  /tam\s*ekran/,
  /(^|\s)ekran(da|ı|a|daki)(\s|$)/,
  /(^|\s)fare(yi|ye)?(\s|$)/,
  /tıkla/,
  /(içine|icine|ne|na)\s+(.+\s)?yaz/,
  /bilgisayar(ı|ımı|ıma|ımda)\s*(kullan|kontrol)/,
  /uzaktan\s*kontrol/,
  /(youtube|chrome|tarayıcı|not defteri|notepad|word|excel).*(aç|başlat).*(ve|sonra)\s+.*(yaz|oynat|seç|kaydet)/,
];

/** Sohbet cümlesi bilgisayarı kullanmayı gerektiriyor gibi mi (görev kartı önerisi için). Görevi başlatmaz; yalnız öneri çıkarır. */
export function computerTaskHint(text: string): boolean {
  const t = text.toLocaleLowerCase('tr').trim();
  return t.length >= 6 && COMPUTER_HINTS.some(re => re.test(t));
}
