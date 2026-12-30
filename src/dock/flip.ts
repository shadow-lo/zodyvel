// Dock hareketi: yer değiştiren öğe eski yerinden yenisine kayar (FLIP), gelen büyüyerek belirir, giden küçülerek
// kaybolur. Yalnız transform ve opacity; boşta hiçbir şey çalışmaz. Kimlik `data-k`. `bar-*` öğelerinin zemini iki
// yarımdan oluşur (`.l`, `.r`): genişlik canlandırılmaz, yarımlar kayar ve köşeler bozulmaz.
import type { MotionLevel } from '../lib/motion';

export const EASE = 'cubic-bezier(0.3, 0.7, 0.2, 1)';
export const LEAVE = 'cubic-bezier(0.5, 0, 0.8, 0.3)';
export const SPRING =
  'linear(0, 0.0427, 0.1468, 0.2826, 0.4284, 0.569, 0.6951, 0.8016, 0.8869, 0.9515, 0.9976, 1.0278, 1.0453, 1.0531, 1.0539, 1.0502, 1.0438, 1.0361, 1.0282, 1.0208, 1.0143, 1.009, 1.0047, 1.0016, 0.9994, 0.9981, 1)';
/** En uzun hareketin süresi (gecikme dahil); tıklama alanı bundan sonra yeniden kırpılır. */
export const FLIP_MS = 420;

type Opts = { easing?: string; delay?: number; fill?: FillMode };

/** Hareket düzeyine göre süre, gecikme ve eğri (saf, testli): Kapalı'da anında, Az'da kısa ve yaysız. */
export function timing(level: MotionLevel, ms: number, o: Opts = {}): { duration: number; delay: number; easing: string } {
  const full = level === 'full';
  return {
    duration: level === 'off' ? 1 : full ? ms : Math.min(160, ms),
    delay: full ? (o.delay ?? 0) : 0,
    easing: !full && o.easing === SPRING ? EASE : (o.easing ?? EASE),
  };
}

export function play(el: Element, frames: Keyframe[], ms: number, level: MotionLevel, o: Opts = {}): Animation {
  return el.animate(frames, { id: 'flip', fill: o.fill ?? 'backwards', ...timing(level, ms, o) });
}

type Box = { left: number; top: number; right: number };
/** Öğenin eski yerinden yenisine kayması: başlangıç transform'u, kıpırdamadıysa null (saf, testli). */
export function shift(a: Box, b: Box): string | null {
  const x = a.left - b.left;
  const y = a.top - b.top;
  return Math.abs(x) + Math.abs(y) > 0.5 ? `translate(${x}px, ${y}px)` : null;
}

/** Yeni gelen öğe ne zaman belirir (saf, testli): "Ayarla" ve "Bitti" karoların yerine gelir, karolar kayıp yer açana
 *  kadar görünmez. Hepsi `FLIP_MS` içinde biter. */
export const enter = (key: string): { ms: number; delay: number } => (key.startsWith('edit-') ? { ms: 150, delay: 270 } : { ms: 360, delay: 60 });

export type Snap = Map<string, { el: HTMLElement; box: Box }>;

/** Bütün `data-k` öğelerinin o anki yeri (süren hareket dahil), `root`a göre. */
export function snap(root: HTMLElement): Snap {
  const base = root.getBoundingClientRect();
  const out: Snap = new Map();
  for (const el of root.querySelectorAll<HTMLElement>('[data-k]')) {
    const r = el.getBoundingClientRect();
    out.set(el.dataset.k!, { el, box: { left: r.left - base.left, top: r.top - base.top, right: r.right - base.left } });
  }
  return out;
}

export function flip(root: HTMLElement, before: Snap, level: MotionLevel): void {
  for (const a of root.getAnimations({ subtree: true })) if (a.id === 'flip') a.cancel();
  const after = snap(root);
  for (const [k, now] of after) {
    const old = before.get(k);
    if (k.startsWith('bar-')) {
      if (!old) continue;
      const sides: [string, number][] = [
        ['.l', old.box.left - now.box.left],
        ['.r', old.box.right - now.box.right],
      ];
      for (const [side, x] of sides) {
        const half = now.el.querySelector(`:scope > ${side}`);
        if (half && Math.abs(x) > 0.5) play(half, [{ transform: `translateX(${x}px)` }, { transform: 'none' }], 300, level);
      }
    } else if (!old) {
      const { ms, delay } = enter(k);
      play(now.el, [{ transform: 'scale(0.4)', opacity: 0 }, { transform: 'none', opacity: 1 }], ms, level, { easing: SPRING, delay });
    } else {
      const from = shift(old.box, now.box);
      if (from) play(now.el, [{ transform: from }, { transform: 'none' }], 300, level);
    }
  }
  for (const [k, old] of before) if (!after.has(k) && !k.startsWith('bar-')) leave(root, old.el, old.box, level);
}

/** Giden öğenin kopyası eski yerinde küçülerek kaybolur. */
function leave(root: HTMLElement, el: HTMLElement, box: Box, level: MotionLevel): void {
  if (level === 'off') return;
  const ghost = el.cloneNode(true) as HTMLElement;
  ghost.removeAttribute('data-k');
  ghost.removeAttribute('data-key');
  ghost.removeAttribute('data-tile');
  ghost.setAttribute('aria-hidden', 'true');
  ghost.inert = true;
  Object.assign(ghost.style, { position: 'absolute', left: `${box.left}px`, top: `${box.top}px`, margin: '0', transform: 'none' });
  root.append(ghost);
  const done = () => ghost.remove();
  play(ghost, [{ transform: 'none', opacity: 1 }, { transform: 'scale(0.4)', opacity: 0 }], 200, level, { easing: LEAVE, fill: 'both' }).finished.then(done, done);
}
