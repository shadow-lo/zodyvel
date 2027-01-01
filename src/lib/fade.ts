// Profil değişirken pencere kısaca solar, yeni görünümle belirir (Rust profiles.rs `FADE`). Hareketin "Tam" olması
// Rust'ta denetlenir. Yalnız opacity; bitince öğede stil ya da animasyon kalmaz.
import { on } from './ipc';

const OUT_MS = 120;
const IN_MS = 200;
/** Belirme olayı gelmezse pencere görünmez kalmasın. */
const SAFETY_MS = 2000;

export function watchFade(): void {
  let out: Animation | null = null;
  let safety: ReturnType<typeof setTimeout> | undefined;
  const show = () => {
    clearTimeout(safety);
    const from = out;
    out = null;
    if (!from) return;
    document.getElementById('app')?.animate([{ opacity: 0 }, { opacity: 1 }], { duration: IN_MS, easing: 'ease-out' });
    from.cancel();
  };
  on<boolean>('profiles://fade', hide => {
    if (!hide) {
      // Yeni görünüm iki karede yerleşir; eskisinden sıçrama görünmez.
      requestAnimationFrame(() => requestAnimationFrame(show));
      return;
    }
    if (matchMedia('(prefers-reduced-motion: reduce)').matches) return;
    out?.cancel();
    out = document.getElementById('app')?.animate([{ opacity: 1 }, { opacity: 0 }], { duration: OUT_MS, easing: 'ease-in', fill: 'forwards' }) ?? null;
    clearTimeout(safety);
    safety = setTimeout(show, SAFETY_MS);
  });
}
