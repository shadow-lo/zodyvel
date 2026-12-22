// G4 uzun yazı standardı: sığmayan tek satır "…" yerine sağ kenarda yumuşakça solar (maske, base.css
// .fx-long); tam metin yalnız fare üstüne gelince bir kez kayar (transform, WAAPI) ve başa döner.
// Boşta hiçbir iş yok: ölçüm yalnız ilk çizimde, metin değişince ve fare girince.
// Yalnız düz metin içeren öğelerde kayar (Svelte'in metin düğümü iç span'e taşınır, referansı bozulmaz).

function still(el: HTMLElement): boolean {
  return !!el.closest('.reduce-motion, .less-motion') || (typeof matchMedia === 'function' && matchMedia('(prefers-reduced-motion: reduce)').matches);
}

export function fadeText(el: HTMLElement, _text?: unknown) {
  let run: HTMLElement | null = null;
  let anim: Animation | null = null;
  const wrap = () => {
    if (run?.parentNode === el) return run;
    const nodes = [...el.childNodes];
    if (!nodes.length || nodes.some(n => n.nodeType !== Node.TEXT_NODE)) return null;
    run = document.createElement('span');
    run.className = 'fx-run';
    for (const n of nodes) run.appendChild(n);
    el.appendChild(run);
    return run;
  };
  const over = () => Math.max(0, el.scrollWidth - el.clientWidth);
  const measure = () => el.classList.toggle('fx-long', over() > 1);
  const enter = () => {
    const o = over();
    if (o <= 1 || anim || still(el)) return;
    const inner = wrap();
    if (!inner) return;
    const shift = `translateX(-${o + 6}px)`;
    anim = inner.animate(
      [
        { transform: 'none', offset: 0 },
        { transform: 'none', offset: 0.12 },
        { transform: shift, offset: 0.7 },
        { transform: shift, offset: 0.88 },
        { transform: 'none', offset: 1 },
      ],
      { duration: Math.min(9000, Math.max(1800, o * 45)), easing: 'ease-in-out' },
    );
    anim.onfinish = anim.oncancel = () => (anim = null);
  };
  requestAnimationFrame(measure);
  el.addEventListener('mouseenter', enter);
  return {
    update() {
      anim?.cancel();
      requestAnimationFrame(measure);
    },
    destroy() {
      anim?.cancel();
      el.removeEventListener('mouseenter', enter);
    },
  };
}
