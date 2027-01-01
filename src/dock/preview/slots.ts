// Önizleme kartının görüntü yuvası (saf, testli): CSS dikdörtgeni → pencerenin istemci alanına göre fiziksel piksel.
// DWM küçük resmi bu dikdörtgene çizilir (src-tauri/src/dock/peek.rs). `inset` yuvanın kenarlığı kadar içeri alır,
// görüntü kenarlığın üstüne binmesin.

export type CssRect = { left: number; top: number; right: number; bottom: number };
export type Slot = { hwnd: number; left: number; top: number; right: number; bottom: number };

export function toSlot(hwnd: number, r: CssRect, dpr: number, inset = 1): Slot {
  const scale = dpr > 0 ? dpr : 1;
  const px = (v: number) => Math.round(v * scale);
  const left = px(r.left + inset);
  const top = px(r.top + inset);
  return { hwnd, left, top, right: Math.max(left, px(r.right - inset)), bottom: Math.max(top, px(r.bottom - inset)) };
}

/** Kartta orta tuş (Windows görev çubuğu gibi). `mousedown` da durdurulur: WebView2 otomatik kaydırmayı açmasın. */
export function onMiddle(run: () => void) {
  const middle = (e: MouseEvent) => {
    if (e.button !== 1) return false;
    e.preventDefault();
    return true;
  };
  return {
    onmousedown: (e: MouseEvent) => void middle(e),
    onauxclick: (e: MouseEvent) => {
      if (middle(e)) run();
    },
  };
}
