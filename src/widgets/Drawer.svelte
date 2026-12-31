<script lang="ts">
  // Widget çekmecesi (W2): pencerelerin üstünde, çentikten büyüyerek açılan panel. Ne zaman, hangi kenarda ve hangi
  // widget'la açılacağına Rust karar verir (kısayol, çentik, fare çekilmesi, Esc, dışarı tıklama; `View`); bu sayfa
  // animasyonu oynatır ve bitince `done` der (DrawerRoot). Kısayollar çentiğinde yalnız bir widget görünür.
  // Çekmecenin kendi listesi ve yerleşimi vardır (wd.drawerList, wd.drawerPlaces; hesap drawer-layout.ts); masaüstünü
  // etkilemez. "Düzenle" açıkken kartlar sürüklenir, boyutlanır, eklenir ve kaldırılır; Rust o sırada çekmeceyi kapatmaz.
  // Gövde raydaki yaydır (sheet.ts): çentiğin biçiminden doğar, oraya toplanır, yarıda dönülürse bulunduğu yerden sürer.
  // Kartlar yerleri örtülünce belirir, sonra halkaları dolar. Yalnız transform/opacity; boşta hareket ve zamanlayıcı yok.
  import { onMount, tick, untrack } from 'svelte';
  import { call, inTauri, on } from '../lib/ipc';
  import { motionLevel, osReducedMotion } from '../lib/motion';
  import Zody from '../mascot/Zody.svelte';
  import AddList from './AddList.svelte';
  import Card from './Card.svelte';
  import { wd } from './data.svelte';
  import { arrange, DRAWER_WIDTH, heightOf, keep, panelTop, sized, soloHeight, stretch, type DrawerView } from './drawer-layout';
  import EditTools from './EditTools.svelte';
  import type { Box, Grip, Place, SizeName } from './layout';
  import { WIDGET_NAMES, type WidgetId } from './model';
  import { fade, LESS_MS, painted, sweep } from './rail/motion';
  import { Mover } from './rail/mover';
  import { Body, CLOSE, MOVE, settle, type Shape, type Spring } from './rail/spring';
  import { ATTACHED_PIECES, covered, FREE_PIECES, openShape, region, sheetPieces, shutShape, sizeOf, type SheetPiece } from './sheet';
  import { missingWidgets, shownWidgets, useStreams } from './streams.svelte';

  let { done }: { done: (turn: number) => void } = $props();

  /** Bu kadar oynamadan sürükleme sayılmaz. */
  const SLOP = 4;

  let view = $state.raw<DrawerView>({ turn: 0, kind: 'widgets', side: 'right', only: null, offset: 0, center: innerHeight * 0.46, notch: 124, top: 18, bottom: innerHeight - 18, logo: false });
  let phase = $state<'off' | 'open' | 'closing'>('off');
  /** Windows'un animasyonları kapalı: "Tam" seçiliyken de "Az" uygulanır (lib/motion.ts). Her açılışta bakılır. */
  let calm = $state(false);
  const motion = $derived(motionLevel({ reduceMotion: false, motion: wd.motion }, calm));
  /** Panelin ölçülen boyu; yeri buna göre bulunur. */
  let tall = $state(0);
  const y = $derived(panelTop(view, tall));
  let editing = $state(false);
  let panel: HTMLElement | undefined = $state();
  let scroller: HTMLElement | undefined = $state();
  let stage: HTMLElement | undefined = $state();
  let inner: HTMLElement | undefined = $state();
  let closeTimer: ReturnType<typeof setTimeout> | undefined;
  let restTimer: ReturnType<typeof setTimeout> | undefined;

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

  // ── Gövde ──
  const mover = new Mover<SheetPiece>(new Body(untrack(() => shutShape(view, 0))));
  /** Gövde açık hâline yöneldi; bundan sonra panelin boyu değişirse onu izler. */
  let aimed = false;

  /** Gövdeyi bulunduğu yerden yeni hâline götürür. Pencerenin geri kalanı tıklamayı alttaki uygulamaya geçirir: hareket
   *  sürerken iki hâlin bütünü, durunca yalnız panel bildirilir. */
  function go(goal: Partial<Shape>, spring: Spring): void {
    const full = motion === 'full';
    const from = mover.body.shape(mover.elapsed);
    const old = mover.body.goal;
    mover.parts = [...stage!.querySelectorAll<HTMLElement>('[data-p]')].map(el => [el.dataset.p as SheetPiece, el]);
    mover.go(goal, spring, full, s => sheetPieces(s, view));
    clearTimeout(restTimer);
    const to = mover.body.goal;
    const rest = () => report(region(to, null, view, innerWidth));
    if (!full) return rest();
    // Yarıda kesilen hareketin hedefi de hâlâ görünür olabilir (hızı sürer).
    const [y, end] = [Math.min(from.y, old.y), Math.max(from.y + from.h, old.y + old.h)];
    report(region(to, { w: Math.max(from.w, old.w), y, h: end - y }, view, innerWidth));
    restTimer = setTimeout(rest, settle(spring) * 1000);
  }
  function report(boxes: number[][]): void {
    void call('widgets_region', { boxes });
  }
  // Panelin boyu açıkken değişti (düzenleme, yeni widget): gövde yayla yeni boyuna gider.
  $effect(() => {
    const goal = openShape(view, y, tall);
    untrack(() => {
      const now = mover.body.goal;
      if (phase === 'open' && aimed && (now.h !== goal.h || now.y !== goal.y)) go(goal, MOVE);
    });
  });

  /** Kartlar (ve başlık) gövde yerlerini örttüğü an, çentikten dışarı doğru belirir; sonra halkaları dolar. */
  function reveal(): void {
    const { w } = sizeOf(view);
    const x = view.side === 'right' ? 10 : -10;
    const items = [...inner!.querySelectorAll<HTMLElement>('[data-in]')].map(el => ({ el, box: el.getBoundingClientRect() }));
    for (const { el, box } of items) {
      // Kaydırılan listede yalnız görünen kartlar oynar.
      if (box.bottom < view.top || box.top > view.bottom) {
        fade(el, { opacity: 1 }, 'off');
        continue;
      }
      const delay = Math.max(110, covered(t => mover.body.shape(t), box.top, Math.min(box.bottom, y + tall), w) - 50);
      const dy = (view.center - (box.top + box.bottom) / 2) * 0.07;
      fade(el, { opacity: 1 }, 'full', { ms: 240, delay, from: { opacity: 0, transform: `translate(${x}px, ${dy.toFixed(1)}px) scale(.94)` } });
      el.querySelectorAll<HTMLElement>('[data-fill]').forEach((ring, i) => sweep(ring, 0, Number(ring.dataset.fill), 'full', delay + 60 + i * 40));
    }
  }

  export async function open(next: DrawerView): Promise<void> {
    const same = next.side === view.side && next.center === view.center && next.only === view.only && next.offset === view.offset && next.notch === view.notch;
    // Kapanırken geri dönüldü: hareket bulunduğu yerden döner. Başka ekranda, kenarda ya da widget'la açıldıysa baştan başlar.
    const back = phase === 'closing' && same;
    const again = phase === 'open' && same;
    clearTimeout(closeTimer);
    const fresh = !back && !again;
    if (fresh) reset();
    view = next;
    calm = osReducedMotion();
    phase = 'open';
    await tick();
    if (view !== next || phase !== 'open' || !panel || !inner || !stage) return;
    tall = panel.offsetHeight;
    await tick();
    if (view !== next || phase !== 'open') return;
    if (fresh) mover.body = new Body(shutShape(view, tall));
    if (motion === 'less') fade(stage, { opacity: 1 }, 'less', { from: { opacity: fresh ? 0 : undefined } });
    // Çubuktan ayrı panelin kapalı hâli ekranda yoktur: belirerek başlar.
    else fade(stage, { opacity: 1 }, view.offset && fresh ? motion : 'off', { ms: 90, from: { opacity: 0 } });
    aimed = true;
    go(openShape(view, y, tall), MOVE);
    if (fresh) {
      fade(inner, { opacity: 1 }, 'off');
      if (motion === 'full') reveal();
    } else if (back) fade(inner, { opacity: 1 }, motion, { ms: 160, delay: Math.max(0, covered(t => mover.body.shape(t), y, y + tall, sizeOf(view).w) - 50) });
  }
  export function close(): void {
    if (phase !== 'open') return;
    phase = 'closing';
    aimed = false;
    const { turn } = view;
    if (motion === 'less') fade(stage!, { opacity: 0 }, 'less');
    else {
      fade(inner!, { opacity: 0 }, motion, { ms: 80 });
      go(shutShape(view, tall), CLOSE);
      if (view.offset) fade(stage!, { opacity: 0 }, motion, { ms: 140, delay: 260 });
    }
    closeTimer = setTimeout(async () => {
      gone();
      // Boş kare ekrana çizildikten sonra: pencere sonra başka yerde açılınca eski panel bir an görünmesin.
      await painted();
      if (phase === 'off') done(turn);
    }, { full: settle(CLOSE) * 1000, less: LESS_MS, off: 0 }[motion]);
  }
  /** Rust pencereyi animasyonsuz gizledi (çentik sürükleniyor, kenar değişti) ya da kapanış bitti. */
  export function gone(): void {
    reset();
    phase = 'off';
  }
  /** Süren hareket ve zamanlayıcı kalmaz. */
  function reset(): void {
    clearTimeout(closeTimer);
    clearTimeout(restTimer);
    mover.stop();
    aimed = false;
    if (inner) fade(inner, { opacity: 0 }, 'off');
  }

  /** Düzenleme açılınca gelen alt satır: gövde uzarken belirir. */
  const appear = (_: Element) => (motion === 'off' ? {} : { duration: 160, delay: motion === 'full' ? 140 : 0, css: (t: number) => `opacity: ${t}` });

  onMount(() => {
    void call<boolean>('widgets_editing').then(e => e && setEditing(true));
    const stop = on<boolean>('widgets://edit', setEditing);
    const watch = new ResizeObserver(() => (tall = panel?.offsetHeight ?? 0));
    if (panel) watch.observe(panel);
    // Tarayıcı önizlemesi: ?duzenle (ötekiler DrawerRoot'ta).
    if (!inTauri) editing = new URLSearchParams(location.search).has('duzenle');
    return () => {
      clearTimeout(closeTimer);
      clearTimeout(restTimer);
      mover.stop();
      watch.disconnect();
      stop();
    };
  });
</script>

<svelte:window onpointermove={move} onpointerup={up} onpointercancel={up} />

<main class="layer {view.side}" class:shown={phase !== 'off'} class:live={phase === 'open'} data-motion={motion} style:--off="{view.offset}px" style:--r="{sizeOf(view).r}px" bind:this={stage}>
  <div class="black" aria-hidden="true">
    {#each view.offset ? FREE_PIECES : ATTACHED_PIECES as k (k)}<i class={k} data-p={k}></i>{/each}
  </div>
  <section bind:this={panel} class="panel" class:editing aria-label="Widget çekmecesi" data-p="slide" style:top="{y}px" style:width="{sizeOf(view).w}px" style:max-height="{view.bottom - view.top}px">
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
        <small>{editing ? ids.includes('gauges') ? 'Halkaları kartın üstünden seç' : 'Sürükle, kenarından boyutlandır' : `${places.length} widget`}</small>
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
            <div class="fit" data-in><Card id={p.id} {editing} /></div>
            {#if editing}
              <EditTools name={WIDGET_NAMES[p.id]} box={p} busy={!!mine?.resizing} grip={(e, g) => down(e, p, g)} size={s => pick(p, s)} remove={() => remove(p.id)} />
            {/if}
          </div>
        {/each}
      </div>
      {#if wd.drawerList && !places.length}<p>Çekmecede widget yok. {editing ? 'Aşağıdan ekle.' : 'Düzenle ile ekleyebilirsin.'}</p>{/if}
    </div>
    {#if editing && missingWidgets(wd.drawerList).length}
      <footer in:appear><AddList ids={missingWidgets(wd.drawerList)} {add} /></footer>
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
  .layer {
    visibility: hidden;
  }
  .layer.shown {
    visibility: visible;
  }
  .layer:not(.live) {
    pointer-events: none;
  }
  /* Gövde: kareler 100 px'ten, köşeler yalnız eşit ölçeklenir (sheet.ts). Sol kenarda aynalanır. */
  .black {
    position: absolute;
    left: calc(100% - var(--off));
    top: 0;
  }
  .left .black {
    left: var(--off);
    transform: scaleX(-1);
  }
  .black i {
    position: absolute;
    left: 0;
    top: 0;
    width: 100px;
    height: 100px;
    background: var(--island);
    transform-origin: 0 0;
  }
  .black :is(.tl, .bl, .tr, .br) {
    width: var(--r);
    height: var(--r);
  }
  .black .tl {
    border-top-left-radius: var(--r);
  }
  .black .bl {
    border-bottom-left-radius: var(--r);
  }
  .black .tr {
    border-top-right-radius: var(--r);
  }
  .black .br {
    border-bottom-right-radius: var(--r);
  }
  .black :is(.up, .down) {
    width: 16px;
    height: 16px;
  }
  .black .up {
    background: radial-gradient(circle at 0 0, transparent 15.5px, var(--island) 16px);
    transform-origin: 100% 100%;
  }
  .black .down {
    background: radial-gradient(circle at 0 100%, transparent 15.5px, var(--island) 16px);
    transform-origin: 100% 0;
  }
  .panel {
    position: absolute;
    display: flex;
  }
  .right .panel {
    right: var(--off);
  }
  .left .panel {
    left: var(--off);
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
  header button {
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
  header button:hover {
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
    padding: 12px 16px 16px;
    border-top: 1px solid var(--line);
  }
  [data-motion='less'] .editing .place,
  [data-motion='off'] .editing .place {
    transition: none;
  }
</style>
