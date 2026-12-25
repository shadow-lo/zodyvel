// Piksel görünümü adada, Dock'ta, Dock'un panellerinde ve Başlat'ta: kök bileşen bağlamı kurar, simgeler ve Zody oradan
// okur. Ayarlar ve widget pencerelerinde bağlam yoktur; aynı bileşenler orada bugünkü çizimiyle kalır.
import { getContext, setContext } from 'svelte';
import type { PixelTone } from './pixel';

const PIXEL = Symbol('pixel');

/** Canlı değerler: tema ya da renk değişince okuyan bileşenler yenilenir. */
export interface PixelLook {
  readonly on: boolean;
  readonly tone: PixelTone;
}

export const providePixel = (look: PixelLook) => setContext(PIXEL, look);
/** Bileşen başlatılırken çağrılmalı. Bağlam kurulmamış pencerede null. */
export const usePixel = (): PixelLook | null => getContext<PixelLook | undefined>(PIXEL) ?? null;
