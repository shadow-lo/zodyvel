// Tema = bu tablodaki kayıt + tek CSS dosyası. Yerleşim, boy ve davranış temadan etkilenmez.
import type { RingThemeId } from './types';
import './kara.css';
import './piksel.css';

export interface RingTheme {
  id: RingThemeId;
  /** Dilim köşeleri: yuvarlak ya da düz. Düz köşelide seçim tek renktir, yuvarlakta öğenin rengi. */
  slice: 'round' | 'flat';
  icons: 'line' | 'pixel';
}

export const RING_THEMES: Record<RingThemeId, RingTheme> = {
  kara: { id: 'kara', slice: 'round', icons: 'line' },
  piksel: { id: 'piksel', slice: 'flat', icons: 'pixel' },
};
