// Sayfada çalışır (tara.mjs): görünen her yazının yerini ölçer, sorunları döndürür. Türkçe sonuçla karşılaştırılır.
(() => {
  const out = [];
  const vis = el => {
    for (let e = el; e && e !== document.documentElement; e = e.parentElement) {
      const s = getComputedStyle(e);
      if (s.display === 'none' || s.visibility === 'hidden' || Number(s.opacity) < 0.05) return false;
      if (e.matches('.warm, [inert]')) return false;
    }
    return true;
  };
  const name = el => el.tagName.toLowerCase() + [...el.classList].filter(c => !/^(svelte-|on$|sel$)/.test(c)).map(c => `.${c}`).join('');
  const path = el => {
    const p = [];
    for (let e = el; e && e.id !== 'app' && p.length < 14; e = e.parentElement) p.unshift(`${name(e)}:${[...(e.parentElement?.children ?? [])].indexOf(e)}`);
    return p.join('>');
  };
  const short = el => {
    const p = [];
    for (let e = el; e && e.id !== 'app' && p.length < 4; e = e.parentElement) p.unshift(name(e));
    return p.join(' > ');
  };
  // Yazıyı kesen ilk kutular: kayan kutu dikeyde kesmez, yatayda kayması sorundur.
  const clips = el => {
    const list = [];
    for (let e = el; e && e !== document.body; e = e.parentElement) {
      const s = getComputedStyle(e);
      const r = e.getBoundingClientRect();
      if (s.overflowX !== 'visible' || s.overflowY !== 'visible' || s.clipPath !== 'none') {
        const m = /inset\(([\d.]+)px ([\d.]+)px ([\d.]+)px ([\d.]+)px/.exec(s.clipPath);
        const box = m ? { left: r.left + +m[4], right: r.right - m[2], top: r.top + +m[1], bottom: r.bottom - m[3] } : r;
        list.push({ e, box, x: s.overflowX, y: s.overflowY, dots: s.textOverflow === 'ellipsis' || (s.webkitLineClamp && s.webkitLineClamp !== 'none') });
      }
      if (s.position === 'fixed') break;
    }
    return list;
  };
  const texts = [];
  const walk = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
  for (let n = walk.nextNode(); n; n = walk.nextNode()) {
    if (!n.data.trim() || n.parentElement.closest('script, style, noscript')) continue;
    const el = n.parentElement;
    if (!vis(el)) continue;
    const range = document.createRange();
    range.selectNodeContents(n);
    const rects = [...range.getClientRects()].filter(r => r.width > 0.5 && r.height > 0.5);
    if (!rects.length) continue;
    const box = { left: Math.min(...rects.map(r => r.left)), right: Math.max(...rects.map(r => r.right)), top: Math.min(...rects.map(r => r.top)), bottom: Math.max(...rects.map(r => r.bottom)) };
    const lines = new Set(rects.map(r => Math.round(r.top / 4))).size;
    texts.push({ el, box, lines, text: n.data.trim().slice(0, 50) });
  }
  const add = (kind, t, extra = '') => out.push({ kind, path: path(t.el), at: short(t.el), text: t.text, extra, box: Object.values(t.box).map(Math.round) });
  for (const t of texts) {
    let shown = { ...t.box };
    const font = parseFloat(getComputedStyle(t.el).fontSize);
    // Satır kutusu yazıdan uzundur: dikeyde harfin gövdesine bakılır.
    const slack = (t.box.bottom - t.box.top) / t.lines - font;
    let scrolled = false;
    for (const c of clips(t.el)) {
      const over = { l: c.box.left - shown.left, r: shown.right - c.box.right, t: c.box.top - shown.top - slack / 2, b: shown.bottom - c.box.bottom - slack / 2 };
      const scrollX = /auto|scroll/.test(c.x);
      const scrollY = /auto|scroll/.test(c.y);
      if (!scrolled && Math.max(over.l, over.r) > 1.5) add(c.dots ? 'nokta' : scrollX ? 'yatay-kayma' : 'kesik-x', t, `${Math.round(Math.max(over.l, over.r))}px ${name(c.e)}`);
      if (!scrollY && !scrolled && Math.max(over.t, over.b) > 1.5) add(c.dots ? 'nokta' : 'kesik-y', t, `${Math.round(Math.max(over.t, over.b))}px ${name(c.e)}`);
      if (scrollX || scrollY) scrolled = true;
      shown = { left: Math.max(shown.left, c.box.left), right: Math.min(shown.right, c.box.right), top: Math.max(shown.top, c.box.top), bottom: Math.min(shown.bottom, c.box.bottom) };
      if (shown.right - shown.left < 1 || shown.bottom - shown.top < 1) break;
    }
    t.shown = shown;
    // Zemini ya da kenarı olan en yakın kutudan taşma (düğme, hap, etiket).
    for (let e = t.el, i = 0; e && i < 4 && e !== document.body; e = e.parentElement, i++) {
      const s = getComputedStyle(e);
      if (s.display === 'inline') continue;
      if ((s.backgroundColor === 'rgba(0, 0, 0, 0)' && s.backgroundImage === 'none' && s.borderTopWidth === '0px') || s.position === 'fixed') continue;
      const r = e.getBoundingClientRect();
      const o = Math.max(r.left - shown.left, shown.right - r.right);
      const v = Math.max(r.top - shown.top, shown.bottom - r.bottom) - slack / 2;
      if (o > 1.5) add('tasma-x', t, `${Math.round(o)}px ${name(e)}`);
      if (v > 1.5) add('tasma-y', t, `${Math.round(v)}px ${name(e)}`);
      break;
    }
    if (t.lines > 1) add('satir', t, `${t.lines}`);
    if (t.el.closest('button, [role=button], a, label, h1, h2, h3, h4') && t.lines > 1) add('dugme-satir', t, `${t.lines}`);
    if (shown.right > innerWidth + 1 || shown.left < -1) add('ekran-disi', t);
  }
  // Üst üste binen yazılar.
  for (let i = 0; i < texts.length; i++) {
    for (let j = i + 1; j < texts.length; j++) {
      const [a, b] = [texts[i], texts[j]];
      if (a.el === b.el || a.el.contains(b.el) || b.el.contains(a.el)) continue;
      const w = Math.min(a.shown.right, b.shown.right) - Math.max(a.shown.left, b.shown.left);
      const h = Math.min(a.shown.bottom, b.shown.bottom) - Math.max(a.shown.top, b.shown.top);
      if (w > 2 && h > 5) add('ust-uste', a, `${Math.round(w)}x${Math.round(h)} "${b.text.slice(0, 24)}" ${name(b.el)}`);
    }
  }
  // Kutudan dışarı itilen düğme ve simgeler.
  for (const el of document.querySelectorAll('button, input, svg, img, [role=button]')) {
    if (!vis(el)) continue;
    const r = el.getBoundingClientRect();
    if (r.width < 2 || r.height < 2) continue;
    for (const c of clips(el.parentElement)) {
      if (/auto|scroll/.test(c.x) || /auto|scroll/.test(c.y)) break;
      const o = Math.max(c.box.left - r.left, r.right - c.box.right, c.box.top - r.top, r.bottom - c.box.bottom);
      if (o > 2) {
        out.push({ kind: 'oge-kesik', path: path(el), at: short(el), text: (el.getAttribute('aria-label') ?? el.textContent ?? '').trim().slice(0, 40), extra: `${Math.round(o)}px ${name(c.e)}`, box: [r.left, r.top, r.right, r.bottom].map(Math.round) });
        break;
      }
    }
  }
  return out;
})()
