<script lang="ts">
  // Halkanın kendisi: öğeler doğrudan üstünde seçilir ve sürüklenir (design/cember-menu/cember-ayar.html, düzen A).
  // Klavye: oklar gezer, Shift+ok taşır, ↑ kategoriye girer, ↓ çıkar, Delete kaldırır, Esc bırakır.
  import { onMount } from 'svelte';
  import { ringLook } from '../../cember/look';
  import { motionLevel, osReducedMotion } from '../../lib/motion';
  import { data } from '../../lib/store.svelte';
  import Ring from '../../ring/Ring.svelte';
  import type { RingItem, RingView } from '../../ring/types';
  import type { RingEditor } from './draft.svelte';
  import { KINDS } from './kinds';
  import { find, fit, under, type Node } from './model';

  let { ed, press }: { ed: RingEditor; press: (e: PointerEvent, node: Node | null, click: () => void) => void } = $props();

  /** Açılış hareketi bu kadar sürer; sonrasında yeni gelen dilim beklemeden yerine oturur. */
  const READY_MS = 900;
  let el: HTMLElement;
  let [width, height] = $state([0, 0]);
  let [open, ready] = $state([false, false]);

  const look = $derived(ringLook(data.settings.appearance));
  const motion = $derived(motionLevel(data.settings.island, osReducedMotion()));

  const item = (n: Node): RingItem => ({
    id: n.id,
    name: n.name,
    note: '',
    icon: n.icon,
    color: n.color,
    image: n.drawn ? null : ed.icons[n.same],
    items: n.items?.map(item),
    more: n.kind === 'auto' || n.kind === 'group',
    mark: n.id === ed.drag?.item.id ? 'ghost' : n.items?.length === 0 ? 'dim' : null,
  });

  const view = $derived.by((): RingView => {
    const { drag, found } = ed;
    const items = ed.view.map(item);
    const lit = drag ? drag.into : ed.sel;
    const sub = ed.view.findIndex(n => n.id === ed.open);
    const subSel = ed.view[sub]?.items?.findIndex(n => n.id === lit) ?? -1;
    const sel = subSel >= 0 ? sub : ed.view.findIndex(n => n.id === lit);
    let current: RingView['current'] = null;
    if (drag) {
      const into = find(ed.view, drag.into)?.node;
      if (into) current = { name: into.name, note: 'İçine koy' };
      else current = { name: drag.item.name, note: drag.at ? 'Buraya koy' : drag.own ? 'Bırakınca çıkar' : 'Vazgeç' };
    } else if (found) {
      const { node } = found;
      current = { name: node.name, note: node.kind === 'group' ? `${node.items!.length} öğe` : KINDS[node.kind] };
    }
    return { items, open, ready, sel, sub, subSel, current, message: null };
  });

  /** Sürüklerken yerinde durur: halka imlecin altından kaymasın. */
  let held = { x: 0, y: 0, scale: 1 };
  const cam = $derived.by(() => {
    if (ed.drag || !width) return held;
    const index = ed.list.findIndex(n => n.id === ed.open);
    return (held = fit(width, height, ed.list.length, index < 0 ? null : { index, count: ed.list[index]!.items!.length }));
  });

  function toRing(x: number, y: number) {
    const b = el.getBoundingClientRect();
    if (x < b.left || x > b.right || y < b.top || y > b.bottom) return null;
    return [(x - b.left - cam.x) / cam.scale, (y - b.top - cam.y) / cam.scale] as const;
  }

  onMount(() => {
    ed.toRing = toRing;
    const size = new ResizeObserver(() => ([width, height] = [el.clientWidth, el.clientHeight]));
    size.observe(el);
    requestAnimationFrame(() => (open = true));
    const done = setTimeout(() => (ready = true), READY_MS);
    return () => {
      size.disconnect();
      clearTimeout(done);
      ed.toRing = () => null;
    };
  });

  function onpointerdown(e: PointerEvent) {
    const at = toRing(e.clientX, e.clientY);
    const u = at && under(...at, ed.list, ed.open);
    const node = !u || u.in === 'hub' ? null : u.in === 'ring' ? ed.list[u.index]! : u.exact ? u.group.items![u.index]! : null;
    press(e, node, () => ed.choose(node && node.id !== ed.sel ? node.id : null));
  }

  function onkeydown(e: KeyboardEvent) {
    if (ed.drag || e.ctrlKey || e.altKey || e.metaKey) return;
    const { found: f, sel } = ed;
    const by = e.key === 'ArrowRight' ? 1 : e.key === 'ArrowLeft' ? -1 : 0;
    if (by && e.shiftKey) {
      if (sel) ed.shift(sel, by);
    } else if (by) {
      const row = f?.row ?? ed.list;
      const from = f?.index ?? (by > 0 ? -1 : 0);
      ed.choose(row[(from + by + row.length) % row.length]?.id ?? null);
    } else if (e.key === 'ArrowUp') {
      if (f?.node.items?.[0]) ed.choose(f.node.items[0].id);
    } else if (e.key === 'ArrowDown') {
      if (f?.parent) ed.choose(f.parent.id);
    } else if (e.key === 'Delete' && sel) ed.remove(sel);
    else if (e.key === 'Escape' && sel) ed.choose(null);
    else return;
    e.preventDefault();
  }
</script>

<!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
<div
  bind:this={el}
  class="stage"
  class:ready
  class:dragging={!!ed.drag}
  class:files={ed.file}
  class:less-motion={motion === 'less'}
  class:reduce-motion={motion === 'off'}
  role="application"
  tabindex="0"
  aria-label="Halka. Oklarla gez, Shift ve oklarla taşı, Delete ile çıkar."
  {onpointerdown}
  {onkeydown}
>
  <div class="cam" style:transform="translate({cam.x}px, {cam.y}px) scale({cam.scale})">
    <Ring ring={view} theme={look.theme} vars={look.vars} title="Zodyvel" idle="Sürükle, sırala" />
  </div>
</div>

<style>
  .stage {
    position: relative;
    height: 404px;
    overflow: hidden;
    border-radius: 12px;
    outline-offset: -4px;
    cursor: grab;
    touch-action: none;
    user-select: none;
  }
  .stage:focus-visible {
    outline: 2px solid var(--accent);
  }
  .dragging {
    cursor: grabbing;
  }
  .files::after {
    content: '';
    position: absolute;
    inset: 8px;
    border: 2px dashed var(--accent);
    border-radius: 12px;
    pointer-events: none;
  }
  .cam {
    position: absolute;
    left: 0;
    top: 0;
    width: 0;
    height: 0;
  }
  .ready:not(.dragging) .cam {
    transition: transform 0.34s var(--ease);
  }
  .stage :global(.it) {
    transition: transform 0.26s var(--ease);
  }
  .stage :global(.lb) {
    font-size: 13.5px;
    font-weight: 600;
  }
  /* Açılış bitti: sıra değişince yeniden kurulan dilim ve öğe açılış hareketini tekrarlamaz. */
  .stage.ready :global(:is(.near-ring, .far-ring) :is(.wa, .b)) {
    animation: none !important;
  }
</style>
