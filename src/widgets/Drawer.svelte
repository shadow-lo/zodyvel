<script lang="ts">
  // Widget çekmecesi (W2): pencerelerin üstünde, çentikten büyüyerek açılan panel. Ne zaman, hangi kenarda ve hangi
  // widget'la açılacağına Rust karar verir (kısayol, çentik, fare çekilmesi, Esc, dışarı tıklama; `View`); bu sayfa
  // animasyonu oynatır ve bitince `widgets_drawer_hidden` der. Kısayollar çentiğinde yalnız bir widget görünür.
  // Çekmecenin kendi listesi ve yerleşimi vardır (wd.drawerList, wd.drawerPlaces; hesap drawer-layout.ts); masaüstünü
  // etkilemez. "Düzenle" açıkken kartlar sürüklenir, boyutlanır, eklenir ve kaldırılır; Rust o sırada çekmeceyi kapatmaz.
  // Yalnız transform/opacity animasyonu; boşta animasyon yok; "Az/Kapalı" hareket uyulur.
  import { onMount, tick } from 'svelte';
  import { call, inTauri, on } from '../lib/ipc';
  import Zody from '../mascot/Zody.svelte';
  import Card from './Card.svelte';
  import { wd } from './data.svelte';
  import { arrange, DRAWER_WIDTH, heightOf, keep, panelTop, sized, soloHeight, stretch, type DrawerView } from './drawer-layout';
  import EditTools from './EditTools.svelte';
  import type { Box, Grip, Place, SizeName } from './layout';
  import { WIDGET_NAMES, type WidgetId } from './model';
  import { missingWidgets, shownWidgets, useStreams } from './streams.svelte';

  /** Kapanış animasyonunun süresi (ms); Rust'taki yedek zaman aşımı 900 ms. */
  const OUT_MS = { full: 250, less: 140, off: 0 } as const;
  const SETTLE = 'cubic-bezier(0.2, 0.85, 0.25, 1)';
  /** Bu kadar oynamadan sürükleme sayılmaz. */
  const SLOP = 4;

  let view = $state<DrawerView>({ turn: 0, side: 'right', only: null, offset: 0, center: innerHeight * 0.46, notch: 124, top: 18, bottom: innerHeight - 18 });
  let shown = $state(false);
  let closing = false;
  /** Panelin ölçülen boyu; yeri buna göre bulunur. */
  let tall = $state(0);
  const y = $derived(panelTop(view, tall));
  let editing = $state(false);
  let panel: HTMLElement | undefined = $state();
  let scroller: HTMLElement | undefined = $state();
  let backing: HTMLElement | undefined = $state();
  let inner: HTMLElement | undefined = $state();
  let hideTimer: ReturnType<typeof setTimeout> | undefined;
  /** Süren açılış/kapanış animasyonları. */
  let running: Animation[] = [];

  const ids = $derived(shownWidgets('drawer'));
  useStreams(() => (view.only ? [view.only] : ids));

  /** Tutulan kart ve o anki kutusu (tuval koordinatı). */
  let press: { place: Place; pointer: number; x: number; y: number; scroll: number; grip: Grip | null } | null = null;
  let held = $state<{ id: WidgetId; box: Box; resizing: boolean } | null>(null);
  const weekday = $derived.by(() => {
    const text = new Date(wd.now).toLocaleDateString('tr-TR', { weekday: 'long' });
    return text.charAt(0).toLocaleUpperCase('tr') + text.slice(1);
  });
  const places = $derived(arrange(ids, wd.drawerPlaces, held ?? undefined));
  const height = $derived(heightOf(places));

  function store(next: readonly Place[], list?: readonly WidgetId[]): void {
    wd.drawerPlaces = keep(wd.drawerPlaces, next);
    void call('widgets_layout', { places: wd.drawerPlaces, list });
  }

  function down(e: PointerEvent, place: Place, grip: Grip | null): void {
    if (!editing || e.button !== 0 || press) return;
    if (grip) e.stopPropagation();
    press = { place, pointer: e.pointerId, x: e.clientX, y: e.clientY, scroll: scroller?.scrollTop ?? 0, grip };
    (e.currentTarget as HTMLElement).closest<HTMLElement>('.place')!.setPointerCapture(e.pointerId);
  }
  function move(e: PointerEvent): void {
    if (!press || e.pointerId !== press.pointer || !scroller) return;
    // Kenara yaklaşınca liste kayar (yalnız fare oynarken; zamanlayıcı yok).
    const view = scroller.getBoundingClientRect();
    if (held && e.clientY > view.bottom - 36) scroller.scrollTop += 14;
    if (held && e.clientY < view.top + 36) scroller.scrollTop -= 14;
    const dx = e.clientX - press.x;
    const dy = e.clientY - press.y + scroller.scrollTop - press.scroll;
    if (!held && Math.hypot(dx, dy) < SLOP) return;
    const { place, grip } = press;
    const box = grip ? stretch(place.id, place, grip, dx, dy) : { x: place.x + dx, y: place.y + dy, w: place.w, h: place.h };
    held = { id: place.id, box, resizing: !!grip };
  }
  function up(e: PointerEvent): void {
    if (!press || e.pointerId !== press.pointer) return;
    press = null;
    const next = places;
    const changed = held && e.type === 'pointerup';
    if (changed) store(next);
    held = null;
  }

  function pick(place: Place, size: SizeName): void {
    store(arrange(ids, keep(wd.drawerPlaces, places.map(p => (p.id === place.id ? { ...p, ...sized(place, size) } : p)))));
  }
  function remove(id: WidgetId): void {
    const list = (wd.drawerList ?? []).filter(w => w !== id);
    const saved = keep(wd.drawerPlaces, places);
    wd.drawerPlaces = saved;
    wd.drawerList = list;
    store(arrange(shownWidgets('drawer'), saved), list);
  }
  function add(id: WidgetId): void {
    const list = [...(wd.drawerList ?? []), id];
    // Eklenen en alta gelir: eski yeri değil, yalnız boyu hatırlanır.
    const old = wd.drawerPlaces.find(p => p.id === id);
    wd.drawerPlaces = [...places, ...(old ? [{ ...old, y: height + 16 }] : []), ...wd.drawerPlaces.filter(p => p.id !== id && !places.some(q => q.id === p.id))];
    wd.drawerList = list;
    store(arrange(shownWidgets('drawer'), wd.drawerPlaces), list);
    requestAnimationFrame(() => scroller?.scrollTo({ top: scroller.scrollHeight }));
  }

  function setEditing(on: boolean): void {
    editing = on;
    press = null;
    held = null;
  }
  function edit(on: boolean): void {
    if (!inTauri) setEditing(on);
    void call('widgets_edit', { target: 'drawer', on });
  }

  /** Panelin kutusunu bildirir: pencerenin geri kalanı tıklamayı alttaki uygulamaya geçirir. */
  function report(): void {
    if (panel) void call('widgets_region', { boxes: [[panel.offsetLeft, panel.offsetTop, panel.offsetWidth, panel.offsetHeight]] });
  }
  $effect(() => {
    void [view, y, tall];
    report();
  });

  function play(el: Element, frames: Keyframe[], options: KeyframeAnimationOptions): void {
    running.push(el.animate(frames, options));
  }
  /** Zemin çentiğin yerinden ve boyundan büyür (kapanırken oraya döner). */
  const small = () => `scale(${(view.offset || 12) / panel!.offsetWidth}, ${Math.min(1, view.notch / panel!.offsetHeight)})`;

  async function open(next: DrawerView | null) {
    if (!next && inTauri) return;
    clearTimeout(hideTimer);
    if (next) view = next;
    // İlk açılışta ayarlar henüz gelmemiş olabilir: panel boş açılıp sonra büyümesin (en çok 0,5 sn).
    for (let i = 0; !wd.drawerList && i < 20; i++) await new Promise(done => setTimeout(done, 25));
    if (next && view.turn !== next.turn) return;
    const fresh = !shown || closing;
    closing = false;
    shown = true;
    await tick();
    tall = panel?.offsetHeight ?? 0;
    await tick();
    for (const a of running) a.cancel();
    running = [];
    if (!panel || !backing || !inner || wd.motion === 'off') return;
    if (wd.motion === 'less') {
      if (fresh) play(panel, [{ opacity: 0 }, { opacity: 1 }], { duration: 140 });
      return;
    }
    if (fresh) play(backing, [{ transform: small() }, { transform: 'none' }], { duration: 400, easing: SETTLE });
    const from = `translateX(${view.side === 'right' ? 22 : -22}px)`;
    inner.querySelectorAll('[data-in]').forEach((el, i) =>
      play(el, [{ opacity: 0, transform: from }, { opacity: 1, transform: 'none' }], { duration: 260, delay: (fresh ? 110 : 0) + Math.min(i, 8) * 30, easing: SETTLE, fill: 'backwards' }),
    );
  }
  function close() {
    if (closing || !shown) return;
    closing = true;
    clearTimeout(hideTimer);
    const { turn } = view;
    if (panel && backing && inner) {
      if (wd.motion === 'full') {
        play(inner, [{ opacity: 1 }, { opacity: 0 }], { duration: 110, fill: 'both' });
        play(backing, [{ transform: 'none' }, { transform: small() }], { duration: OUT_MS.full, easing: 'cubic-bezier(0.5, 0, 0.8, 0.3)', fill: 'both' });
      } else if (wd.motion === 'less') play(panel, [{ opacity: 1 }, { opacity: 0 }], { duration: OUT_MS.less, fill: 'both' });
    }
    hideTimer = setTimeout(() => {
      shown = false;
      void call('widgets_drawer_hidden', { turn });
    }, OUT_MS[wd.motion]);
  }

  onMount(() => {
    void call<boolean>('widgets_editing').then(e => e && setEditing(true));
    const stops = [on<DrawerView>('drawer://open', open), on('drawer://close', close), on<boolean>('widgets://edit', setEditing)];
    const watch = new ResizeObserver(() => (tall = panel?.offsetHeight ?? 0));
    if (panel) watch.observe(panel);
    if (inTauri) {
      void call<DrawerView | null>('widgets_drawer_view').then(v => {
        if (v && v.turn > view.turn) void open(v);
      });
    } else {
      // Tarayıcı önizlemesi: ?sol, ?kisayol=todos, ?duzenle; fareyle aç/kapat için `drawer` olayı.
      const q = new URLSearchParams(location.search);
      const only = q.get('kisayol') as WidgetId | null;
      editing = q.has('duzenle');
      const demo: DrawerView = { ...view, side: q.has('sol') ? 'left' : 'right', only, offset: q.has('kisayol') ? 42 : 0, notch: only ? 200 : 124 };
      void open(demo);
      window.addEventListener('drawer', () => (shown ? close() : open(null)));
    }
    return () => {
      clearTimeout(hideTimer);
      watch.disconnect();
      for (const stop of stops) stop();
    };
  });
</script>

<svelte:window onpointermove={move} onpointerup={up} onpointercancel={up} />

<main class="layer" data-motion={wd.motion}>
  <section
    bind:this={panel}
    class="panel {view.side}"
    class:shown
    class:editing
    class:solo={!!view.only}
    class:apart={view.offset > 0}
    aria-label="Widget çekmecesi"
    style:top="{y}px"
    style:max-height="{view.bottom - view.top}px"
    style:--off="{view.offset}px"
  >
    <div class="bg" bind:this={backing} style:transform-origin="{view.side === 'right' ? '100%' : '0'} {view.center - y}px"></div>
    <div class="in" bind:this={inner}>
    {#if view.only}
      {#key view.only}
        <div class="only" data-in style:height="{soloHeight(view.only, view)}px"><div class="fit"><Card id={view.only} /></div></div>
      {/key}
    {:else}
    <header data-in>
      <Zody mood="idle" size={30} />
      <div class="tx">
        <b>{editing ? 'Çekmeceyi düzenle' : weekday}</b>
        <small>{editing ? 'Sürükle, kenarından boyutlandır' : `${places.length} widget`}</small>
      </div>
      <button type="button" class:done={editing} onclick={() => edit(!editing)}>{editing ? 'Bitti' : 'Düzenle'}</button>
    </header>
    <div class="scroll" bind:this={scroller}>
      <div class="canvas" style:width="{DRAWER_WIDTH}px" style:height="{height}px">
        {#each places as p (p.id)}
          {@const mine = held?.id === p.id ? held : null}
          {@const b = mine && !mine.resizing ? mine.box : p}
          <!-- svelte-ignore a11y_no_static_element_interactions -->
          <div class="place" class:held={!!mine} style:transform="translate({b.x}px, {b.y}px)" style:width="{p.w}px" style:height="{p.h}px" onpointerdown={e => down(e, p, null)}>
            <div class="fit" data-in><Card id={p.id} /></div>
            {#if editing}
              <EditTools name={WIDGET_NAMES[p.id]} box={p} busy={!!mine?.resizing} grip={(e, g) => down(e, p, g)} size={s => pick(p, s)} remove={() => remove(p.id)} />
            {/if}
          </div>
        {/each}
      </div>
      {#if wd.drawerList && !places.length}<p>Çekmecede widget yok. {editing ? 'Aşağıdan ekle.' : 'Düzenle ile ekleyebilirsin.'}</p>{/if}
    </div>
    {#if editing && missingWidgets(wd.drawerList).length}
      <footer role="group" aria-label="Widget ekle">
        {#each missingWidgets(wd.drawerList) as id (id)}<button type="button" onclick={() => add(id)}>+ {WIDGET_NAMES[id]}</button>{/each}
      </footer>
    {/if}
    {/if}
    </div>
  </section>
</main>

<style>
  .layer {
    position: relative;
    width: 100vw;
    height: 100vh;
    font-family: var(--font, system-ui, sans-serif);
    color: var(--text);
  }
  .panel {
    position: absolute;
    width: 400px;
    display: flex;
    visibility: hidden;
    --r: 28px;
  }
  .panel.shown {
    visibility: visible;
  }
  .panel.right {
    right: var(--off);
  }
  .panel.left {
    left: var(--off);
  }
  .panel.solo {
    width: 330px;
  }
  /* Zemin ayrı katman: çentikten büyürken içindekiler ezilmez. Ekran kenarındaki köşeler düz. */
  .bg {
    position: absolute;
    inset: 0;
    background: var(--island);
    border-radius: var(--r) 0 0 var(--r);
  }
  .left .bg {
    border-radius: 0 var(--r) var(--r) 0;
  }
  .apart {
    --r: 26px;
  }
  .panel.apart .bg {
    border-radius: var(--r);
  }
  .in {
    position: relative;
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    overflow: hidden;
  }
  .only {
    flex: none;
    margin: 12px;
  }
  header {
    flex: none;
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 14px 18px 12px;
  }
  .tx {
    flex: 1;
    display: grid;
    min-width: 0;
  }
  .tx b {
    font-size: 14px;
    font-weight: 650;
  }
  small,
  p {
    color: var(--text-3);
    font-size: 11.5px;
    line-height: 1.45;
  }
  p {
    margin: 0;
    padding: 18px 4px 22px;
  }
  header button,
  footer button {
    flex: none;
    height: 30px;
    padding: 0 14px;
    border: 0;
    border-radius: 15px;
    background: var(--surface-2);
    color: var(--text);
    font: inherit;
    font-size: 12.5px;
    font-weight: 600;
    white-space: nowrap;
    cursor: pointer;
  }
  header button:hover,
  footer button:hover {
    background: var(--surface-3);
  }
  header button.done,
  header button.done:hover {
    background: var(--accent);
    color: var(--on-accent);
  }
  button:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 2px;
  }
  .scroll {
    flex: 0 1 auto;
    min-height: 0;
    padding: 4px 16px 16px;
    overflow: hidden auto;
    scrollbar-width: none;
    overscroll-behavior: contain;
  }
  .canvas {
    position: relative;
  }
  .place {
    position: absolute;
    top: 0;
    left: 0;
  }
  .editing .place {
    cursor: grab;
    touch-action: none;
    transition: transform 180ms cubic-bezier(0.2, 0.8, 0.2, 1);
  }
  .editing .place.held {
    z-index: 1;
    cursor: grabbing;
    transition: none;
  }
  .fit {
    container: w / size;
    width: 100%;
    height: 100%;
  }
  .editing .fit {
    pointer-events: none;
  }
  footer {
    flex: none;
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    padding: 12px 16px 16px;
    border-top: 1px solid var(--line);
  }
  [data-motion='less'] .editing .place,
  [data-motion='off'] .editing .place {
    transition: none;
  }
</style>
