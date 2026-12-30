// Çember menünün görünümü: Ayarlar'da seçilen, "Zodyvel ile aynı" ise temadan gelen (Piksel temasında Piksel,
// diğerlerinde Kara).
import { type PixelTone, pixelToneById } from '../lib/pixel';
import { themeOf } from '../lib/theme';
import type { Settings } from '../lib/types';
import type { RingThemeId } from '../ring/types';

export interface RingLook {
  theme: RingThemeId;
  /** piksel.css değişkenleri; Gümüş'ün renkleri o dosyada durur. */
  vars: Record<`--${string}`, string>;
}

const toneVars = (t: PixelTone): RingLook['vars'] => ({
  '--dot-bg': t.sky[2],
  '--gap': t.sky[2],
  '--dot': `color-mix(in srgb, rgb(${t.dot}) 18%, ${t.sky[2]})`,
  '--pick': `color-mix(in srgb, ${t.accent} 40%, ${t.sky[2]})`,
  '--zody': t.accent,
  '--rim': `rgb(${t.dot} / 0.32)`,
});

export function ringLook(a: Pick<Settings['appearance'], 'layout' | 'pixelTone' | 'ringTheme'>): RingLook {
  const own = a.ringTheme === 'kara' || a.ringTheme === 'piksel' ? a.ringTheme : null;
  if ((own ?? (themeOf(a.layout).tone ? 'piksel' : 'kara')) === 'kara') return { theme: 'kara', vars: {} };
  const tone = pixelToneById(a.pixelTone);
  return { theme: 'piksel', vars: tone.id === 'silver' ? {} : toneVars(tone) };
}
