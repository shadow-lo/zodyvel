<script lang="ts">
  // Masaüstü widget'ları: bütün ekranları kaplayan tek saydam pencerenin yüzeyi. Yer ve boy yalnız düzenleme kipinde
  // değişir (sağ tık › Düzenle ya da Ayarlar): widget sürüklenir, kenarından boyutlanır, kaldırılır, alttaki çubuktan
  // eklenir. Kipi Rust açar/kapatır (widgets_edit; Esc de bitirir), o sırada pencere en üstte ve bütün yüzey tıklanır.
  // Kip kapalıyken yalnız widget kutuları tıklanır: kutular Rust'a bildirilir (widgets_region), bölge onlara kısılır.
  // Fare yoklaması yok. Yerleşim hesabı layout.ts'te: widget'lar üst üste binmez, taşırken komşu hizasına oturur ve
  // çizgisi görünür, sabitlenen (raptiye) yerinden oynamaz. Yerler her ekran düzeni için ayrı saklanır.
  import { onMount, tick } from 'svelte';
  import { call, inTauri, on } from '../lib/ipc';
  import AddBar from './AddBar.svelte';
  import Card from './Card.svelte';
  import EditTools from './EditTools.svelte';
  import { wd } from './data.svelte';
  import { land, merge, primaryOf, resize, resolve, SIZES, sizeName, toCss, withSize, type Box, type Grip, type Guide, type Landing, type Place, type Screen, type SizeName } from './layout';
  import { WIDGET_NAMES, type WidgetId } from './model';
  import { missingWidgets, shownWidgets, useStreams } from './streams.svelte';

  /** Bu kadar oynamadan sürükleme sayılmaz (tıklama bozulmasın). */
  const SLOP = 5;

  let editing = $state(false);
  let screens = $state<Screen[]>([]);
  let dpr = $state(window.devicePixelRatio || 1);

  const ids = $derived(shownWidgets());
  useStreams(() => ids);
  const places = $derived(resolve(ids, wd.places, screens));
  /** Bu ekranlara en küçük boyda da sığmayanlar (çizilmez, düzenleme çubuğunda yazar). */
  const left = $derived(screens.length ? ids.filter(id => !places.some(p => p.id === id)) : []);
  const screenOf = (id: string) => screens.find(s => s.id === id) ?? primaryOf(screens)!;

  /** Süren hareket: basıldığı yer ve o anki hâl. `live` ancak eşik aşılınca dolar. */
  let press: { place: Place; el: HTMLElement; pointer: number; x: number; y: number; grip: Grip | null } | null = null;
  let live = $state<{ id: WidgetId; dx: number; dy: number; box: Box | null; landing: Landing | null } | null>(null);
  let dragged = false;
  /** Son tutulan widget, üst üste gelirse önde durur. */
  let front = $state<WidgetId | null>(null);

  let menu = $state<{ id: WidgetId; x: number; y: number } | null>(null);
  let menuEl = $state<HTMLElement>();
  let menuTimer: ReturnType<typeof setTimeout> | undefined;
  const menuPlace = $derived(menu ? places.find(p => p.id === menu!.id) : undefined);

  const boxOf = (p: Place) => toCss(live?.id === p.id && live.box ? live.box : p, screenOf(p.screen), dpr);

  function report(): void {
    // Hareket sürerken bütün yüzey zaten açık; kutular bırakılınca bir kez bildirilir.
    if (live) return;
    const boxes = places.map(p => {
      const b = boxOf(p);
      return [b.x, b.y, b.w, b.h];
    });
    if (menu && menuEl) boxes.push([menu.x, menu.y, menuEl.offsetWidth, menuEl.offsetHeight]);
    void call('widgets_region', { boxes });
  }
  $effect(report);

  function save(next: Place | null, list?: readonly WidgetId[]): void {
    const shown = places.map(p => (p.id === next?.id ? next : p));
    // Ayar olayı dönene kadar eski yere sıçramasın.
    wd.places = merge(wd.places, shown, screens);
    void call('widgets_layout', { places: wd.places, list });
  }

  function down(e: PointerEvent, place: Place, grip: Grip | null): void {
    if (!editing || e.button !== 0 || press) return;
    if (grip) e.stopPropagation();
    if (place.pinned) return;
    press = { place, el: (e.currentTarget as HTMLElement).closest<HTMLElement>('.place')!, pointer: e.pointerId, x: e.clientX, y: e.clientY, grip };
  }

  function move(e: PointerEvent): void {
    if (!press || e.pointerId !== press.pointer) return;
    const dx = e.clientX - press.x;
    const dy = e.clientY - press.y;
    if (!live) {
      if (Math.hypot(dx, dy) < SLOP) return;
      closeMenu();
      front = press.place.id;
      press.el.setPointerCapture(press.pointer);
    }
    const { place, grip } = press;
    const screen = screenOf(place.screen);
    if (!grip) {
      const from = toCss(place, screen, dpr);
      const landing = land(place.id, { ...from, x: from.x + dx, y: from.y + dy }, place, places, screens, dpr);
      // Hizaya gelince widget çizgiye yapışır; yoksa fareyi izler.
      const to = landing?.guides.length ? toCss(landing.place, screenOf(landing.place.screen), dpr) : null;
      const on = (axis: 'x' | 'y') => landing?.guides.some(g => g.axis === axis);
      live = { id: place.id, dx: to && on('x') ? to.x - from.x : dx, dy: to && on('y') ? to.y - from.y : dy, box: null, landing };
      return;
    }
    const k = dpr / screen.scale;
    const others = places.filter(p => p.id !== place.id && p.screen === place.screen);
    live = { id: place.id, dx: 0, dy: 0, box: resize(place.id, place, grip, dx * k, dy * k, screen, others), landing: null };
  }

  async function up(e: PointerEvent): Promise<void> {
    if (!press || e.pointerId !== press.pointer) return;
    const { place, el } = press;
    const was = live;
    press = null;
    live = null;
    if (!was) return;
    // Sürükleme bitti: aynı basışın tıklaması düğmeye gitmesin.
    dragged = true;
    setTimeout(() => (dragged = false));
    if (e.type === 'pointerup') {
      const from = toCss(place, screenOf(place.screen), dpr);
      const at = { ...from, x: from.x + was.dx, y: from.y + was.dy };
      const next = was.box ? { ...place, ...was.box } : (was.landing?.place ?? place);
      if (next) {
        if (next !== place) save(next);
        const to = toCss(next, screenOf(next.screen), dpr);
        if (!was.box && wd.motion === 'full') {
          el.animate([{ transform: `translate(${at.x - to.x}px, ${at.y - to.y}px)` }, { transform: 'none' }], { duration: 160, easing: 'cubic-bezier(0.2, 0.8, 0.2, 1)' });
        }
      }
    }
    await tick();
    report();
  }

  async function openMenu(e: MouseEvent, place: Place): Promise<void> {
    e.preventDefault();
    if (live || editing) return;
    clearTimeout(menuTimer);
    menu = { id: place.id, x: e.clientX, y: e.clientY };
    await tick();
    if (!menu || !menuEl) return;
    // Menü widget'ın ekranında kalır.
    const s = screenOf(place.screen);
    const right = (s.x + s.w) / dpr - menuEl.offsetWidth - 8;
    const bottom = (s.y + s.h) / dpr - menuEl.offsetHeight - 8;
    menu = { id: place.id, x: Math.min(e.clientX - 6, right), y: Math.min(e.clientY - 6, bottom) };
  }

  function closeMenu(): void {
    clearTimeout(menuTimer);
    menu = null;
  }

  function edit(on: boolean): void {
    closeMenu();
    if (!inTauri) editing = on;
    void call('widgets_edit', { target: 'desktop', on });
  }
  function setEditing(on: boolean): void {
    editing = on;
    press = null;
    live = null;
    closeMenu();
  }
  const sizedTo = (place: Place, size: SizeName) => withSize(place, size, screenOf(place.screen), places);
  function pick(place: Place, size: SizeName): void {
    closeMenu();
    const next = place.pinned ? null : sizedTo(place, size);
    if (next) save(next);
  }
  function pin(place: Place): void {
    closeMenu();
    const { pinned, ...rest } = place;
    save(pinned ? rest : { ...rest, pinned: true });
  }
  function css(g: Guide, screen: Screen): Box {
    return toCss(g.axis === 'x' ? { x: g.at, y: g.from, w: 0, h: g.to - g.from } : { x: g.from, y: g.at, w: g.to - g.from, h: 0 }, screen, dpr);
  }
  async function add(id: WidgetId): Promise<void> {
    if (!wd.list) return;
    const list = [...wd.list, id];
    wd.list = list;
    await tick();
    const fresh = places.find(p => p.id === id);
    front = id;
    save(fresh ?? null, list);
  }
  /** Sabitlenenler dışında bütün yerleri unutur: widget'lar sağ üstten yeniden dizilir. */
  function reset(): void {
    wd.places = wd.places.filter(p => p.pinned);
    void call('widgets_layout', { places: wd.places });
  }

  function remove(gone: Place | undefined): void {
    closeMenu();
    if (!gone || !wd.list) return;
    const list = wd.list.filter(id => id !== gone.id);
    save(gone, list);
    wd.list = list;
  }

  function outside(e: PointerEvent): void {
    if (menu && !(e.target as HTMLElement).closest('.menu')) closeMenu();
  }
  function click(e: MouseEvent): void {
    if (!dragged) return;
    e.preventDefault();
    e.stopPropagation();
  }

  onMount(() => {
    // Tarayıcı önizlemesi: pencere tek ekrandır; `?iki` onu yan yana iki ekrana böler.
    const mock = () => {
      const n = location.search.includes('iki') ? 2 : 1;
      const w = (innerWidth * dpr) / n;
      screens = Array.from({ length: n }, (_, i) => ({ id: `önizleme${i + 1}`, x: i * w, y: 0, w, h: innerHeight * dpr, scale: dpr, primary: i === 0 }));
    };
    if (inTauri) void call<Screen[]>('widgets_screens').then(s => s && (screens = s));
    else mock();
    if (!inTauri) editing = location.search.includes('duzenle');
    void call<boolean>('widgets_editing').then(e => e && setEditing(true));
    const stops = [on<Screen[]>('widgets://screens', s => (screens = s)), on<boolean>('widgets://edit', setEditing)];
    const resized = () => {
      dpr = window.devicePixelRatio || 1;
      if (!inTauri) mock();
      report();
    };
    window.addEventListener('resize', resized);
    window.addEventListener('click', click, true);
    return () => {
      stops.forEach(stop => stop());
      clearTimeout(menuTimer);
      window.removeEventListener('resize', resized);
      window.removeEventListener('click', click, true);
    };
  });
</script>

<svelte:window onpointermove={move} onpointerup={up} onpointercancel={up} onpointerdown={outside} />

<main class="layer" class:editing data-motion={wd.motion}>
  {#if editing}<div class="scrim"></div>{/if}
  {#each places as p (p.id)}
    {@const b = boxOf(p)}
    {@const size = live?.id === p.id && live.box ? live.box : p}
    {@const moving = live?.id === p.id}
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div
      class="place"
      class:moving
      class:pinned={p.pinned}
      class:front={front === p.id}
      style:left="{b.x}px"
      style:top="{b.y}px"
      style:width="{b.w}px"
      style:height="{b.h}px"
      style:transform={moving && !live?.box ? `translate(${live!.dx}px, ${live!.dy}px)` : undefined}
      onpointerdown={e => down(e, p, null)}
      oncontextmenu={e => openMenu(e, p)}
    >
      <div class="fit" style:zoom={screenOf(p.screen).scale / dpr} style:width="{size.w}px" style:height="{size.h}px">
        <Card id={p.id} {editing} />
      </div>
      {#if editing}
        <EditTools name={WIDGET_NAMES[p.id]} box={size} busy={moving && !!live?.box} pinned={p.pinned} pin={() => pin(p)} fits={s => sizedTo(p, s) !== null} grip={(e, g) => down(e, p, g)} size={s => pick(p, s)} remove={() => remove(p)} />
      {/if}
    </div>
  {/each}

  {#if live?.landing}
    {@const s = screenOf(live.landing.place.screen)}
    {#if live.landing.blocked}
      {@const b = toCss(live.landing.place, s, dpr)}
      <div class="landing" style:left="{b.x}px" style:top="{b.y}px" style:width="{b.w}px" style:height="{b.h}px"></div>
    {/if}
    {#each live.landing.guides as g (g.axis + g.at)}
      {@const b = css(g, s)}
      <i class="guide {g.axis}" style:left="{b.x}px" style:top="{b.y}px" style:width="{b.w}px" style:height="{b.h}px"></i>
    {/each}
  {/if}

  {#if menu && menuPlace}
    {@const current = sizeName(menuPlace)}
    <div
      bind:this={menuEl}
      class="menu"
      role="menu"
      tabindex="-1"
      style:left="{menu.x}px"
      style:top="{menu.y}px"
      onpointerenter={() => clearTimeout(menuTimer)}
      onpointerleave={() => (menuTimer = setTimeout(closeMenu, 700))}
    >
      <button type="button" role="menuitem" onclick={() => edit(true)}>Düzenle<small>yer ve boy</small></button>
      <hr />
      {#each Object.entries(SIZES) as [key, s] (key)}
        <button type="button" role="menuitemradio" aria-checked={current === key} disabled={menuPlace.pinned || !sizedTo(menuPlace, key as SizeName)} onclick={() => pick(menuPlace, key as SizeName)}>
          {s.title}<small>{s.w}×{s.h}</small>
        </button>
      {/each}
      <hr />
      <button type="button" role="menuitemcheckbox" aria-checked={!!menuPlace.pinned} onclick={() => pin(menuPlace)}>{menuPlace.pinned ? 'Sabitlemeyi kaldır' : 'Yerine sabitle'}</button>
      <button type="button" role="menuitem" class="danger" onclick={() => remove(menuPlace)}>Kaldır</button>
    </div>
  {/if}
  {#if editing && primaryOf(screens)}
    {@const s = primaryOf(screens)!}
    <!-- Çubuk ana ekranın altında, dock'un üstünde durur. -->
    <div class="bar" class:away={live} style:left="{(s.x + s.w / 2) / dpr}px" style:top="{(s.y + s.h) / dpr - 96}px">
      <AddBar title="Masaüstünü düzenle" hint={left.length ? `Bu ekrana sığmadı: ${left.map(id => WIDGET_NAMES[id]).join(', ')}` : 'Sürükle, kenarından boyutlandır. Esc ile biter.'} ids={missingWidgets(wd.list)} {add} {reset} done={() => edit(false)} />
    </div>
  {/if}
</main>

<style>
  .layer {
    position: relative;
    width: 100vw;
    height: 100vh;
    font-family: var(--font, system-ui, sans-serif);
    color: var(--text);
  }
  .scrim {
    position: absolute;
    inset: 0;
    background: rgb(0 0 0 / 0.38);
  }
  .bar {
    position: absolute;
    z-index: 4;
    transform: translate(-50%, -100%);
    transition: opacity 120ms ease-out;
  }
  /* Taşırken altındaki yer görünsün. */
  .bar.away {
    opacity: 0.15;
    pointer-events: none;
  }
  [data-motion='off'] .bar {
    transition: none;
  }
  .place {
    position: absolute;
  }
  .editing .place {
    cursor: grab;
    touch-action: none;
  }
  /* Düzenlerken kartın düğmeleri çalışmaz; basış sürüklemedir. */
  .editing .fit {
    pointer-events: none;
  }
  .place.front {
    z-index: 1;
  }
  .editing .place.moving {
    z-index: 2;
    cursor: grabbing;
  }
  .editing .place.pinned {
    cursor: default;
  }
  /* Fare dolu yerdeyken bırakılınca oturacağı en yakın boş yer. */
  .landing {
    position: absolute;
    z-index: 1;
    box-sizing: border-box;
    border: 2px dashed var(--accent);
    border-radius: var(--w-r);
    pointer-events: none;
  }
  .guide {
    position: absolute;
    z-index: 3;
    pointer-events: none;
  }
  .guide.x {
    border-left: 1px solid var(--accent);
  }
  .guide.y {
    border-top: 1px solid var(--accent);
  }
  .fit {
    container: w / size;
  }
  .menu {
    position: absolute;
    z-index: 3;
    width: 172px;
    box-sizing: border-box;
    padding: 6px;
    border-radius: 12px;
    background: var(--island);
    border: 1px solid var(--line-strong);
    display: grid;
    gap: 2px;
  }
  .menu button {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    padding: 7px 10px;
    border: 0;
    border-radius: 8px;
    background: none;
    color: inherit;
    font: inherit;
    font-size: 13px;
    text-align: left;
    cursor: pointer;
  }
  .menu button:hover,
  .menu button[aria-checked='true'] {
    background: var(--surface-2);
  }
  .menu button:disabled {
    opacity: 0.4;
    cursor: default;
  }
  .menu small {
    font-size: 11px;
    color: var(--text-3);
    font-variant-numeric: tabular-nums;
  }
  .menu hr {
    width: 100%;
    margin: 3px 0;
    border: 0;
    border-top: 1px solid var(--line);
  }
  .menu .danger {
    color: var(--red, #ff8a8a);
  }
</style>
