// AI aracı plan limitleri (Z7, iki hesap): her hesap için 5 saatlik ve haftalık pencere. Veri köprünün hesap
// başına yazdığı dosyadan (Rust statusline.rs); burada yalnız gösterim. Saf; saat yerel takvime göre yazılır.
// Kalan yüzde gösterilir ("kalan %27"): kullanıcının sorusu "ne kadar hakkım kaldı".
import type { LimitWindow, PlanAccount } from './types';

export type LimitTone = 'ok' | 'warn' | 'bad';

const DAYS = ['Paz', 'Pzt', 'Sal', 'Çar', 'Per', 'Cum', 'Cmt'];
const MIN = 60_000;
const HOUR = 60 * MIN;
/** Son görülme bundan eskiyse kart "son bilinen" der (köprü değerleri en çok 5 dk'da bir tazeler). */
export const STALE_MS = 20 * MIN;

/** Sıfırlanma: bir gün içindeyse "14:30", değilse "Paz 10:00". */
export function resetLabel(at: number, now: number): string {
  const d = new Date(at);
  const time = `${String(d.getHours()).padStart(2, '0')}:${String(d.getMinutes()).padStart(2, '0')}`;
  return at - now < 24 * HOUR ? time : `${DAYS[d.getDay()]} ${time}`;
}

/** Kullanılan yüzdeye göre ton. */
export function limitTone(pct: number): LimitTone {
  return pct >= 90 ? 'bad' : pct >= 75 ? 'warn' : 'ok';
}

/** "2 sa 10 dk", "45 dk", "3 gün". */
export function leftLabel(ms: number): string {
  if (ms < MIN) return '1 dk';
  if (ms < 24 * HOUR) {
    // Önce dakikaya yuvarlanır, sonra bölünür: yoksa "1 sa 60 dk" çıkardı.
    const total = ms < HOUR ? Math.ceil(ms / MIN) : Math.round(ms / MIN);
    if (total < 60) return `${total} dk`;
    const h = Math.floor(total / 60);
    const m = total % 60;
    return m ? `${h} sa ${m} dk` : `${h} sa`;
  }
  return `${Math.round(ms / (24 * HOUR))} gün`;
}

/** "az önce", "12 dk önce", "2 sa önce", "3 gün önce". */
export function agoLabel(ms: number): string {
  if (ms < 2 * MIN) return 'az önce';
  if (ms < HOUR) return `${Math.floor(ms / MIN)} dk önce`;
  if (ms < 24 * HOUR) return `${Math.floor(ms / HOUR)} sa önce`;
  return `${Math.floor(ms / (24 * HOUR))} gün önce`;
}

export interface WindowView {
  /** Kalan yüzde (0–100), yuvarlanmış. Pencere yenilendiyse 100. */
  left: number;
  tone: LimitTone;
  /** "2 sa 10 dk sonra yenilenir" ya da "yenilendi". */
  reset: string;
  /** İpucu: "5 saatlik: %73 kullanıldı · 14:00 yenilenir". */
  title: string;
}

export interface CardView {
  slot: 1 | 2;
  title: string;
  /** "CLI", "Masaüstü", "" (bilinmiyor). */
  source: string;
  five: WindowView | null;
  week: WindowView | null;
  /** live: taze; stale: son bilinen (ago dolu); empty: hiç veri yok. */
  state: 'live' | 'stale' | 'empty';
  ago: string;
}

function windowView(w: LimitWindow | null, name: string, now: number): WindowView | null {
  if (!w) return null;
  if (w.resetsAt <= now) return { left: 100, tone: 'ok', reset: 'yenilendi', title: `${name}: pencere yenilendi` };
  const used = Math.round(w.pct);
  return {
    left: Math.max(0, 100 - used),
    tone: limitTone(w.pct),
    reset: `${leftLabel(w.resetsAt - now)} sonra yenilenir`,
    title: `${name}: %${used} kullanıldı · ${resetLabel(w.resetsAt, now)} yenilenir`,
  };
}

/** Hesaplardan 5 saatlik penceresi en dolu olan; eski ya da boş veri sayılmaz. */
export function fullestFive(accounts: readonly PlanAccount[], now: number): WindowView | null {
  const five = accounts.map(a => cardView(a, now)).flatMap(c => (c.state === 'live' && c.five ? [c.five] : []));
  return five.reduce<WindowView | null>((m, w) => (!m || w.left < m.left ? w : m), null);
}

/** Giriş noktasından kaynak adı. Masaüstü Code sekmesi durum satırını çalıştırıyorsa burada görünür. */
export function sourceName(entry: string): string {
  if (!entry) return '';
  if (/desktop/i.test(entry)) return 'Masaüstü';
  if (/^cli$/i.test(entry)) return 'CLI';
  if (/vscode|jetbrains|ide/i.test(entry)) return 'Editör';
  return entry.slice(0, 16);
}

export function cardView(a: PlanAccount, now: number): CardView {
  const title = a.label.trim() || `${a.slot}. hesap`;
  if (!a.at && !a.fiveHour && !a.sevenDay) return { slot: a.slot, title, source: '', five: null, week: null, state: 'empty', ago: '' };
  const stale = a.at > 0 && now - a.at > STALE_MS;
  return {
    slot: a.slot,
    title,
    source: sourceName(a.entry),
    five: windowView(a.fiveHour, '5 saatlik', now),
    week: windowView(a.sevenDay, 'Haftalık', now),
    state: stale ? 'stale' : 'live',
    ago: stale ? agoLabel(now - a.at) : '',
  };
}

/** Zody Dots için hesap başına kalan yüzde (5 sa ve haftanın darı; yenilenen pencere 100). Veri yoksa null. */
export function dotLimits(accounts: readonly PlanAccount[], now: number): (number | null)[] {
  return accounts.slice(0, 2).map(a => {
    const lefts = [a.fiveHour, a.sevenDay].filter((w): w is LimitWindow => w !== null).map(w => (w.resetsAt <= now ? 100 : Math.max(0, 100 - w.pct)));
    return lefts.length ? Math.min(...lefts) : null;
  });
}
