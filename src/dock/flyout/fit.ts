// Takvim ve ses paneli içeriğine göre boylanır (src-tauri/src/widgets.rs `dock_flyout_fit`): hava kartı, bildirimler
// ya da mikser açılınca pencere uzar, kapanınca kısalır; alt kenar dock'un üstünde sabit kalır. Ekrana sığmazsa Rust
// boyu sınırlar ve içerik kayar. Yalnız çizim değişince ölçülür (ResizeObserver); zamanlayıcı yok.
import { call } from '../../lib/ipc';

/** Panel ile dock arasındaki boşluk: pencere bu kadar uzun, panel onun üstünde biter (dock/mod.rs `FOOT`). */
export const FOOT = 12;

/** İçeriğin doğal boyu: en alttaki çocuğun alt kenarı (transform'dan etkilenmez; açılış kayması sayılmaz). */
export function contentHeight(children: { offsetTop: number; offsetHeight: number; marginBottom: number }[]): number {
  return children.reduce((max, c) => Math.max(max, c.offsetTop + c.offsetHeight + c.marginBottom), 0);
}

/** Svelte eylemi: `node` panelin gövdesi (position: relative), üst öğesi panelin kendisi. */
export function fit(node: HTMLElement) {
  let sent = 0;
  let frame = 0;
  const measure = () => {
    frame = 0;
    const panel = node.parentElement;
    if (!panel) return;
    const kids = [...node.children].filter((c): c is HTMLElement => c instanceof HTMLElement);
    const body = contentHeight(kids.map(c => ({ offsetTop: c.offsetTop, offsetHeight: c.offsetHeight, marginBottom: parseFloat(getComputedStyle(c).marginBottom) || 0 })));
    const ps = getComputedStyle(panel);
    const chrome = ['paddingTop', 'paddingBottom', 'borderTopWidth', 'borderBottomWidth'].reduce((s, k) => s + (parseFloat(ps[k as keyof CSSStyleDeclaration] as string) || 0), 0);
    const height = Math.ceil(body + chrome) + FOOT;
    const asked = Math.abs(height - sent) <= 1;
    // Kaydırma yalnız istenen boy verildikten sonra hâlâ sığmıyorsa (ekran sınırı); büyürken çubuk görünmesin.
    node.classList.toggle('scroll', asked && body > node.clientHeight + 1);
    if (body <= 0 || asked) return;
    sent = height;
    // Boy değişmezse (ör. zaten ekran sınırında) gövde yeniden boylanmaz: bir kez daha bak.
    void call('dock_flyout_fit', { height }).then(() => window.setTimeout(schedule, 60));
  };
  const schedule = () => {
    if (!frame) frame = requestAnimationFrame(measure);
  };
  const sizes = new ResizeObserver(schedule);
  const watchKids = () => {
    sizes.disconnect();
    sizes.observe(node);
    for (const c of node.children) sizes.observe(c);
    schedule();
  };
  const kids = new MutationObserver(watchKids);
  kids.observe(node, { childList: true });
  watchKids();
  return {
    destroy() {
      sizes.disconnect();
      kids.disconnect();
      if (frame) cancelAnimationFrame(frame);
    },
  };
}
