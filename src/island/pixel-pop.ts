// Piksel teması: sekme değişince yeni sekmenin çevresinden bir kez dokuz küçük kare sıçrar (en çok 0,5 sn, yalnız
// transform ve opacity). Bitince kareler kalkar; Animasyon Az ya da Kapalı iken hiç çağrılmaz.
const COUNT = 9;

export function pixelPop(tab: HTMLElement): void {
  const reach = tab.offsetWidth * 0.42;
  for (let i = 0; i < COUNT; i++) {
    const dot = document.createElement('i');
    dot.className = 'px-spk';
    dot.setAttribute('aria-hidden', 'true');
    tab.append(dot);
    const a = (Math.PI * 2 * i) / COUNT + 0.3;
    const out = 20 + (i % 3) * 7;
    const at = (x: number, y: number) => `translate(${Math.cos(a) * x}px, ${Math.sin(a) * y}px)`;
    const run = dot.animate(
      [
        { transform: at(reach, 12), opacity: 1 },
        { transform: `${at(reach + out, 12 + out * 0.6)} scale(0.35)`, opacity: 0 },
      ],
      { duration: 360 + (i % 3) * 70, easing: 'cubic-bezier(0.2, 0.7, 0.3, 1)' },
    );
    const gone = () => dot.remove();
    run.finished.then(gone, gone);
  }
}
