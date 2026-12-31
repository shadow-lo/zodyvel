// Rayın içeriğinin kısa hareketleri: belirme, sönme ve halkanın dolması. Yalnız transform ve opacity; yarıda kesilen
// hareket bulunduğu yerden sürer.
import type { wd } from '../data-core.svelte';

type Motion = (typeof wd)['motion'];
const EASE = 'cubic-bezier(.2,.8,.2,1)';
/** "Az" hareket: yalnız bu kadar süren belirme ve sönme. */
export const LESS_MS = 120;

const running = new WeakMap<Element, Animation>();

interface Look {
  opacity: number;
  transform?: string;
}

/** Öğeyi bulunduğu hâlden (ya da `from`'dan) yeni hâline götürür. */
export function fade(el: HTMLElement, to: Look, motion: Motion, { ms = 160, delay = 0, from = {} }: { ms?: number; delay?: number; from?: Partial<Look> } = {}): void {
  const now = getComputedStyle(el);
  const start = { opacity: String(from.opacity ?? now.opacity), transform: from.transform ?? now.transform };
  const goal = { opacity: String(to.opacity), transform: to.transform ?? 'none' };
  running.get(el)?.cancel();
  Object.assign(el.style, goal);
  if (motion === 'off') return;
  if (motion === 'less') [start.transform, ms, delay] = [goal.transform, LESS_MS, 0];
  running.set(el, el.animate([start, goal], { duration: ms, delay, easing: to.opacity ? EASE : 'linear', fill: 'backwards' }));
}

/** Halkayı `from` payından `to` payına doldurur (0–1). Sağ yarım, sol yarım ve uç ayrı döner. */
export function sweep(ring: Element, from: number, to: number, motion: Motion, delay = 0): void {
  const turns = [(p: number) => Math.min(p, 0.5), (p: number) => Math.max(0, p - 0.5), (p: number) => p];
  ring.querySelectorAll<HTMLElement>('[data-arc]').forEach((el, k) => {
    const at = (p: number) => `rotate(${(turns[k]!(p) * 360).toFixed(2)}deg)`;
    running.get(el)?.cancel();
    el.style.transform = at(to);
    if (motion !== 'full') return;
    // Kareler eğriyi kendileri taşır: iki yarım tam üstte buluşur, uç onlardan ayrılmaz.
    const steps = Array.from({ length: 25 }, (_, i) => ({ transform: at(from + (to - from) * (1 - (1 - i / 24) ** 3)) }));
    running.set(el, el.animate(steps, { duration: 420, delay, fill: 'backwards' }));
  });
}

/** Son çizim ekrana geçti (pencere gizliyse beklemez). */
export function painted(): Promise<void> {
  return new Promise(done => {
    setTimeout(done, 60);
    requestAnimationFrame(() => requestAnimationFrame(() => done()));
  });
}
