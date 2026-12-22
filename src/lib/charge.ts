// Şarj anı (Aya Notch'tan yalnız fikir; kod ve görsel kopya değil): dizüstünde kablo takılınca kapalı adanın
// çentiği kısa bir an yeşil yıldırım, pil yüzdesi ve saat olur; kablo çıkınca daha sessiz bir hâli, şarjdayken
// pil %100'e varınca bir kez "Doldu" çıkar. Saf fonksiyonlar; çizim parts/ChargeMoment.svelte'de.
// Yoklama yok: girdi Rust power.rs'in güç olayından gelen önceki/sonraki pil durumudur.
import type { Battery } from './types';

export type ChargeKind = 'plug' | 'unplug' | 'full';

export interface ChargeView {
  /** Değişince giriş animasyonu yeniden oynar. */
  key: string;
  kind: ChargeKind;
  /** 0–100 */
  percent: number;
  /** "16:42" */
  clock: string;
}

/** Görünme süreleri: takınca ~2 sn, çıkarınca daha kısa, dolunca okunsun diye biraz uzun. */
export const CHARGE_HOLD_MS: Record<ChargeKind, number> = { plug: 2200, unplug: 1600, full: 3000 };

/** Kapsül boyu (çentik ölçüsü): takma/çıkarma kısa, "Doldu" yazısı daha geniş. */
export const CHARGE_H = 36;
export const CHARGE_W: Record<ChargeKind, number> = { plug: 236, unplug: 236, full: 300 };

const pad = (n: number) => String(n).padStart(2, '0');

export function clockText(now: number): string {
  const d = new Date(now);
  return `${pad(d.getHours())}:${pad(d.getMinutes())}`;
}

/** Hangi an: takıldı, çıkarıldı ya da şarjdayken %100'e vardı. İlk okuma (önceki yok) an üretmez.
 * `fullShown`: bu takılışta "Doldu" zaten gösterildi mi (çağıran tutar, kablo çıkınca sıfırlar). */
export function chargeMoment(before: Battery | null, after: Battery | null, now: number, fullShown: boolean): ChargeView | null {
  if (!before || !after) return null;
  const base = { percent: after.percent, clock: clockText(now) };
  if (!before.plugged && after.plugged) return { key: `charge:plug:${now}`, kind: 'plug', ...base };
  if (before.plugged && !after.plugged) return { key: `charge:unplug:${now}`, kind: 'unplug', ...base };
  if (after.plugged && !fullShown && after.percent >= 100 && before.percent < 100) return { key: `charge:full:${now}`, kind: 'full', ...base };
  return null;
}

/** Ekran okuyucu ve başlık için tek satır. */
export function chargeLabel(v: ChargeView): string {
  if (v.kind === 'full') return `Pil doldu, kabloyu çıkarabilirsin. Saat ${v.clock}`;
  if (v.kind === 'plug') return `Şarj oluyor, pil yüzde ${v.percent}. Saat ${v.clock}`;
  return `Pilden çalışıyor, pil yüzde ${v.percent}. Saat ${v.clock}`;
}
