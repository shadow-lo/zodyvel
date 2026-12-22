// G12 animasyon düzeyi: Tam / Az / Kapalı. Saf fonksiyon; ada ve ayarlar aynı kuralı kullanır.
// Windows'ta "Animasyon efektleri" kapalıysa (prefers-reduced-motion) Tam seçili olsa bile Az uygulanır.
import type { MotionLevel } from './types';

export type { MotionLevel };

export function motionLevel(island: { reduceMotion: boolean; motion?: MotionLevel }, osReduce = false): MotionLevel {
  const chosen: MotionLevel = island.reduceMotion ? 'off' : (island.motion ?? 'full');
  return chosen === 'full' && osReduce ? 'less' : chosen;
}

/** Ayarlar sayfası için: seçimi iki alana birden yazar ('off' eski reduceMotion ile aynı tutulur). */
export function setMotion(island: { reduceMotion: boolean; motion?: MotionLevel }, level: MotionLevel): void {
  island.motion = level;
  island.reduceMotion = level === 'off';
}

export function osReducedMotion(): boolean {
  return typeof matchMedia === 'function' && matchMedia('(prefers-reduced-motion: reduce)').matches;
}

/** Ses çubukları çalarken oynasın mı (17.12.2026): kendi anahtarı açıksa (eski dosyada yoksa açık) ve Hareket
 *  "Kapalı" değilse. Windows animasyonları kapalıyken (Hareket "Az"a iner) de oynar: istek açıkça bu anahtarda. */
export function eqLive(island: { eqAnim?: boolean }, motion: MotionLevel): boolean {
  return island.eqAnim !== false && motion !== 'off';
}
