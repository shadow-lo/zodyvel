// Piksel teması: bildirim kartı, ara boy, küçük pencereler ve ses göstergesinin zemini. Renk başına bir kez çizilir, resim
// adresi verilir; CSS onu sağ alta yaslı arka plan olarak kullanır (styles/pixel.css). Resim gelene kadar düz koyu renk.
import type { PixelTone } from '../lib/pixel';
import { CARD, CARD_LIGHTS, cardCells } from './pixel-ground';

/** Resmi çizer ve `ready` ile `url(...)` değerini verir. Dönen işlev resmi bırakır (`ready(null)`). */
export function paintCard(tone: PixelTone, ready: (url: string | null) => void): () => void {
  let url: string | null = null;
  let live = true;
  const canvas = document.createElement('canvas');
  const dpr = Math.min(2, Math.max(1, window.devicePixelRatio || 1));
  canvas.width = Math.ceil(CARD.w * dpr);
  canvas.height = Math.ceil(CARD.h * dpr);
  const g = canvas.getContext?.('2d');
  if (g) {
    g.scale(dpr, dpr);
    for (const l of CARD_LIGHTS) {
      const haze = g.createRadialGradient(l.x, l.y, 0, l.x, l.y, l.r);
      haze.addColorStop(0, `rgb(${tone.haze} / ${l.a})`);
      haze.addColorStop(1, `rgb(${tone.haze} / 0)`);
      g.fillStyle = haze;
      g.fillRect(0, 0, CARD.w, CARD.h);
    }
    g.fillStyle = `rgb(${tone.dot})`;
    cardCells((x, y, a) => {
      g.globalAlpha = a;
      g.fillRect(x, y, 3, 3);
    });
    canvas.toBlob(blob => {
      if (!live || !blob) return;
      url = URL.createObjectURL(blob);
      ready(`url("${url}")`);
    });
  }
  return () => {
    live = false;
    if (!url) return;
    URL.revokeObjectURL(url);
    ready(null);
  };
}
