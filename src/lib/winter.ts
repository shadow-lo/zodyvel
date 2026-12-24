// Kış daveti (24.12.2026; design/kis-daveti): önceki sürümden güncelleyene bir kez "Kış temamızı denemek ister
// misin?" sorulur. Kimin göreceği ve ne zaman; saf. Zamanlama island/shell/winter.svelte.ts, çizim parts/Winter.svelte.
import type { Size } from '../island/levels';
import type { Settings } from './types';

export const WINTER_SIZE: Size = { w: 460, h: 196 };
/** Açılıştan (ya da masaya dönüşten) bu kadar sonra sorulur. */
export const WINTER_WAIT_MS = 4000;
/** Ekrandayken bu kadar süre hiç dokunulmazsa kapanır, bir daha sorulmaz. */
export const WINTER_IDLE_MS = 60_000;
/** Evet'ten sonraki kısa yazı. */
export const WINTER_BYE_MS = 2600;
/** Noel ağacı davetten en az bu kadar sonra çıkar. */
export const WINTER_REST_MS = 60_000;

/** '': bu soru daha değerlendirilmedi; 'due': sorulacak; 'done': soruldu ya da hiç sorulmayacak. */
export type WinterAsk = '' | 'due' | 'done';

const isWinter = (look: Settings['appearance']) => look.layout === 'pixel' && look.pixelTone === 'winter';

/** Açılışta bir kez: önceki sürümün kaydı yoksa ilk kurulumdur, sorulmaz. Kış zaten açıksa da sorulmaz. */
export function winterNext(ask: WinterAsk, previousVersion: string, look: Settings['appearance']): WinterAsk {
  if (ask === 'done' || !previousVersion || isWinter(look)) return 'done';
  return 'due';
}

/** Yalnız kış aylarında (Aralık, Ocak, Şubat). */
export const winterDue = (settings: Settings, now: Date): boolean =>
  settings.island.winterAsk === 'due' && [11, 0, 1].includes(now.getMonth()) && !isWinter(settings.appearance);
