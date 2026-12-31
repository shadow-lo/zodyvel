<script lang="ts">
  // Çentikteki ray: siyah gövde, halkalar, halkanın yanındaki kart, dişli ve panel. Halkaların ne gösterdiğini AiRail ve
  // SystemRail hesaplar; burada biçim, hareket ve fare var. Kapalı hâli çentiğin çıkıntısıyla aynıdır (Rust `notch.rs`):
  // ray onun üstünde büyür, kapanınca o şekle toplanıp silinir. Ne zaman açılıp kapanacağına (fare, Esc, dışarı tıklama)
  // Rust karar verir (`widgets/track.rs`). Hareket yalnız transform/opacity; duran rayda animasyon ve zamanlayıcı yok.
  import { onDestroy, onMount, tick, untrack, type Snippet } from 'svelte';
  import { call } from '../../lib/ipc';
  import { motionLevel, osReducedMotion } from '../../lib/motion';
  import type { DrawerKind } from '../../lib/types';
  import { wd } from '../data-core.svelte';
  import type { DrawerView } from '../drawer-layout';
  import { changed, railNotes, shownRings, withHidden, type RailChange, type RailKind, type RailNote, type RingView, type RowView } from './kinds';
  import { block, boxes, CARD, cardAt, cellTop, moving, nubZone, panelHeight, panelZone, railHeight, railZone, ringUnder, type Cell, type Zone } from './layout';
  import { fade, LESS_MS, painted, sweep } from './motion';
  import Ring from '../Ring.svelte';
  import { Mover } from './mover';
  import Panel from './Panel.svelte';
  import { BLACK_PIECES, Body, cardSeed, cardShape, CLOSE, MOVE, nubShape, PANEL_MOVE, panelShape, pieces, railShape, settle, type Piece, type Shape, type Spring } from './spring';

  interface Props {
    kind: RailKind;
    /** Bütün halkalar, sırasıyla; kapalı olanlar yalnız panelde görünür. */
    rows: RowView[];
    cell: Cell;
    /** Halkanın ortası; `small`: panelin satırındaki küçük simge. */
    center: Snippet<[RingView, boolean]>;
    /** Halkaların ortası için seçenekler; boşsa panelde satırı yok. */
    faces: readonly (readonly [id: string, name: string])[];
    face: string;
    /** Kapalı noktanın rengi: onay ya da cevap bekleyen var (sarı). */
    waiting?: boolean;
    press: (id: string) => void;
    /** Kapanış bitti (`turn`: hangi açılış). */
    done: (turn: number) => void;
  }
  let { kind, rows, cell, center, faces, face, waiting = false, press, done }: Props = $props();

  /** Açıldıktan sonra kart bu kadar bekler: geçerken üstünden geçilen halka kartını açmasın (ms). */
  const ARM = { open: 320, back: 150 } as const;
  const START = { turn: 0, kind: 'ai', side: 'right', only: null, offset: 0, center: innerHeight / 2, notch: 60, top: 18, bottom: innerHeight - 18, logo: false } as const;

  /** off: çizilmiyor · rail · panel: dişlinin paneli · closing: çıkıntıya toplanıyor. */
  let phase = $state<'off' | 'rail' | 'panel' | 'closing'>('off');
  let view = $state.raw<DrawerView>(START);
  /** Kartı açık olan halka. */
  let active = $state<string | null>(null);
  let pinned = $state(false);
  /** Panelin içeriği ilk açılışta kurulur. */
  let paneled = $state(false);
  /** Windows'un animasyonları kapalı: "Tam" seçiliyken de "Az" uygulanır (lib/motion.ts). Her açılışta bakılır. */
  let calm = $state(false);
  const motion = $derived(motionLevel({ reduceMotion: false, motion: wd.motion }, calm));

  const rings = $derived(shownRings(rows));
  const rail = $derived(block(view, railHeight(rings.length, cell.h)));
  const notes = $derived(railNotes(kind, { agents: wd.agentsOn, system: wd.systemOn, noAi: wd.noAi }, wd.rail?.limits ?? true));
  const panel = $derived(block(view, panelHeight(rows.length, faces.length > 0, notes.length)));
  const cardOf = (id: string) => cardAt(rail, Math.max(0, rings.findIndex(r => r.id === id)), rings.length, cell.h);
  const cardHeight = $derived(rings.length === 1 ? Math.max(CARD.h, rail.h) : CARD.h);

  let stage: HTMLElement;
  let sheet: HTMLElement;
  const all = (selector: string) => [...stage.querySelectorAll<HTMLElement>(selector)];

  // ── Gövde ──
  const mover = new Mover<Piece>(new Body(nubShape(START.center)));
  /** Şu an görünebilen yer; hareket sürerken iki hâlin bütünü. */
  let zone: Zone = nubZone(START.center);
  let zoneTimer: ReturnType<typeof setTimeout> | undefined;
  let closeTimer: ReturnType<typeof setTimeout> | undefined;
  let armTimer: ReturnType<typeof setTimeout> | undefined;

  /** Gövdeyi bulunduğu yerden yeni hâline götürür. */
  function go(goal: Partial<Shape>, spring: Spring, next: Zone): void {
    const full = motion === 'full';
    mover.go(goal, spring, full, s => pieces(s, view.side, view.center));
    clearTimeout(zoneTimer);
    zone = full ? moving(zone, next) : next;
    report();
    if (!full) return;
    zoneTimer = setTimeout(() => {
      zone = next;
      report();
    }, settle(spring) * 1000);
  }
  function report(): void {
    void call('widgets_region', { boxes: boxes(zone, view.side, innerWidth) });
  }

  // ── Halkalar ve kart ──
  /** Halkaların ekrandaki doluluğu; halkalar gizliyken boş. */
  const drawn = new Map<string, number>();
  let ringsOn = false;

  function showRings(wait = 0): void {
    ringsOn = true;
    const mid = (rings.length - 1) / 2;
    all('.ring').forEach((el, i) => {
      // Ortadaki önce ve kenardan, ötekiler çentiğin yerinden dağılarak gelir.
      const far = Math.abs(i - mid);
      const delay = wait + 60 + far * 45 + (i > mid ? 25 : 0);
      const x = far < 0.1 ? 22 : 8;
      const y = (view.center - (cellTop(rail, i, cell.h) + cell.h / 2)) * 0.35;
      fade(el, { opacity: 1 }, motion, { ms: 260, delay, from: { transform: `translate(${view.side === 'right' ? x : -x}px,${y}px) scale(.35)` } });
      if (motion === 'full') for (const text of el.querySelectorAll<HTMLElement>('[data-t]')) fade(text, { opacity: 1 }, 'full', { delay: delay + 110, from: { opacity: 0, transform: 'translateY(-3px)' } });
      const ring = rings[i];
      if (ring) fill(el, ring, 0, delay + 40);
    });
  }
  function fill(el: Element, ring: RingView, from: number, delay = 0): void {
    if (ring.fill === null) return;
    sweep(el, from, ring.fill, motion, delay);
    drawn.set(ring.id, ring.fill);
  }
  function hideRings(): void {
    ringsOn = false;
    drawn.clear();
    for (const el of all('.ring')) fade(el, { opacity: 0, transform: 'scale(.55)' }, motion, { ms: 75 });
  }
  // Yeni ölçüm: yalnız değeri değişen halka döner.
  $effect(() => {
    for (const ring of rings) {
      const from = drawn.get(ring.id) ?? 0;
      if (!ringsOn || ring.fill === null || ring.fill === from) continue;
      const el = all('.ring').find(r => r.dataset.id === ring.id);
      if (el) untrack(() => fill(el, ring, from));
    }
  });

  function pick(id: string): void {
    if (id === active || phase !== 'rail') return;
    const card = cardOf(id);
    const [first, old] = [active === null, active];
    // Görünen bir kart (panele girip hemen dönüldü) yerinden sıçramaz, oradan gelir.
    if (first && mover.body.shape(mover.elapsed).tw < 2) mover.body.put(cardSeed(card));
    active = id;
    go(cardShape(card), MOVE, railZone(rail, card));
    for (const el of all('.face')) {
      if (el.dataset.id !== id) {
        fade(el, { opacity: 0 }, el.dataset.id === old ? motion : 'off', { ms: 65 });
        continue;
      }
      fade(el, { opacity: 1 }, 'off');
      const x = view.side === 'right' ? 5 : -5;
      el.querySelectorAll<HTMLElement>('[data-l]').forEach((line, i) => fade(line, { opacity: 1 }, motion, { ms: 170, delay: (first ? 255 : 165) + i * 32, from: { opacity: 0, transform: `translateX(${x}px)` } }));
    }
  }
  function hideCard(ms = 65): void {
    active = null;
    for (const el of all('.face')) fade(el, { opacity: 0 }, motion, { ms });
  }

  // ── Fare ──
  let armed = 0;
  /** Farenin son yeri: kenardan uzaklığı ve yüksekliği. */
  let mouse: { d: number; y: number } | null = null;

  function hover(): void {
    if (phase !== 'rail' || !mouse) return;
    const wait = armed - performance.now();
    if (wait > 0) {
      // Duran fare yeni olay göndermez: süre dolunca bulunduğu yere bir kez daha bakılır.
      armTimer ??= setTimeout(() => {
        armTimer = undefined;
        hover();
      }, wait + 1);
      return;
    }
    const i = ringUnder(rail, rings.length, cell.h, mouse.d, mouse.y);
    if (i !== null) pick(rings[i]!.id);
  }
  function moved(e: PointerEvent): void {
    mouse = { d: view.side === 'right' ? innerWidth - e.clientX : e.clientX, y: e.clientY };
    hover();
  }
  /** İğneli kart fare gidince de açık kalır. Panelde sürüklerken de tutulur: fare panelden taşarsa ray kapanmasın. */
  function hold(on: boolean): void {
    void call('widgets_drawer_pin', { turn: view.turn, on });
  }
  function pin(): void {
    pinned = !pinned;
    hold(pinned);
  }

  // ── Dişli ve panel ──
  function togglePanel(): void {
    if (phase === 'panel') toRail();
    else if (phase === 'rail') toPanel();
  }
  function toPanel(): void {
    if (pinned) pin();
    phase = 'panel';
    paneled = true;
    hideCard();
    hideRings();
    go(panelShape(panel), PANEL_MOVE, panelZone(panel));
    fade(sheet, { opacity: 1 }, motion, { ms: 200, delay: 300, from: { opacity: 0 } });
  }
  function toRail(): void {
    phase = 'rail';
    armed = performance.now() + ARM.back;
    fade(sheet, { opacity: 0 }, motion, { ms: 80 });
    go(railShape(rail), PANEL_MOVE, railZone(rail, null));
    showRings(motion === 'full' ? 120 : 0);
  }
  function change(next: RailChange): void {
    if (!wd.rail) return;
    if (next.rings) next = { ...next, rings: withHidden(next.rings, wd.rail[kind]) };
    wd.rail = changed(wd.rail, kind, next);
    void call('widgets_rail', { kind, change: next });
  }
  /** Çentikte bundan sonra başka bir şey açılacak. Rust o an rayı gizler: önce ray kendi hareketiyle kapanır. */
  function leave(open: DrawerKind): void {
    close(() => void call('widgets_rail', { kind, change: { open } }));
  }
  /** Ayarlar'ın bir sayfası. Pencere kapalıysa hangi sayfayla açılacağını ortak depodan okur (settings/state.svelte.ts). */
  function settings(page: RailNote['page']): void {
    try {
      localStorage.setItem('zodyvel.settings.page', page);
    } catch {
      // Depo kapalıysa son sayfasıyla açılır.
    }
    void call('open_settings', { page });
    close();
  }

  // Halka sayısı açıkken değişti (panelde açıldı, ikinci hesap göründü): gövde yeni boyuna gider.
  const layout = $derived(`${rings.map(r => r.id).join()}/${rows.length}/${faces.length}/${notes.length}`);
  let laid = '';
  $effect(() => {
    const old = laid;
    laid = layout;
    if (!old || old === layout) return;
    untrack(() => {
      if (phase === 'panel') go(panelShape(panel), MOVE, panelZone(panel));
      if (phase !== 'rail') return;
      if (active !== null && !rings.some(r => r.id === active)) hideCard();
      const card = active === null ? null : cardOf(active);
      go({ ...railShape(rail), ...(card && cardShape(card)) }, MOVE, railZone(rail, card));
      for (const el of all('.ring')) if (el.style.opacity !== '1') fade(el, { opacity: 1 }, motion);
    });
  });

  // ── Açılış ve kapanış ──
  export async function open(next: DrawerView): Promise<void> {
    // Kapanırken geri dönüldü: hareket bulunduğu yerden döner. Başka ekranda ya da kenarda açıldıysa baştan başlar.
    const back = phase === 'closing' && next.side === view.side && next.center === view.center;
    if (!back) reset(next.center);
    clearTimeout(closeTimer);
    view = next;
    calm = osReducedMotion();
    pinned = false;
    phase = 'rail';
    await tick();
    if (view !== next || phase !== 'rail') return;
    armed = performance.now() + ARM.open;
    if (motion === 'less') fade(stage, { opacity: 1 }, 'less', { from: { opacity: back ? undefined : 0 } });
    go(railShape(rail), MOVE, railZone(rail, null));
    showRings();
  }
  export function close(after?: () => void): void {
    if (phase !== 'rail' && phase !== 'panel') return;
    const { turn, center } = view;
    phase = 'closing';
    pinned = false;
    if (motion === 'less') {
      // Az hareket: gövde küçülmez, bütün ray söner ve altındaki çıkıntı görünür.
      fade(stage, { opacity: 0 }, 'less');
    } else {
      hideCard(75);
      hideRings();
      fade(sheet, { opacity: 0 }, motion, { ms: 80 });
      go(nubShape(center), CLOSE, nubZone(center));
    }
    const time = { full: settle(CLOSE) * 1000, less: LESS_MS, off: 0 }[motion];
    closeTimer = setTimeout(async () => {
      gone();
      // Boş kare ekrana çizildikten sonra: pencere sonra başka yerde açılınca eski ray bir an görünmesin.
      await painted();
      if (phase !== 'off') return;
      done(turn);
      after?.();
    }, time);
  }
  /** Pencere animasyonsuz gizlendi (çentik taşındı, kenar değişti) ya da kapanış bitti. */
  export function gone(): void {
    reset(view.center);
    phase = 'off';
  }
  /** Her şey kapalı hâline döner; süren hareket ve zamanlayıcı kalmaz. */
  function reset(center: number): void {
    for (const timer of [zoneTimer, closeTimer, armTimer]) clearTimeout(timer);
    armTimer = undefined;
    mover.stop();
    mover.body = new Body(nubShape(center));
    zone = nubZone(center);
    active = null;
    pinned = paneled = ringsOn = false;
    mouse = null;
    drawn.clear();
    fade(stage, { opacity: 1 }, 'off');
    for (const el of [...all('.ring, .face'), sheet]) fade(el, { opacity: 0 }, 'off');
  }

  onMount(() => {
    mover.parts = all('[data-p]').map(el => [el.dataset.p as Piece, el]);
  });
  onDestroy(() => {
    for (const timer of [zoneTimer, closeTimer, armTimer]) clearTimeout(timer);
    mover.stop();
  });
</script>

<svelte:window onpointermove={moved} />
<svelte:document onmouseleave={() => (mouse = null)} />

<main class="stage {view.side}" class:live={phase === 'rail' || phase === 'panel'} data-phase={phase} data-motion={motion} bind:this={stage}>
  <div class="black" aria-hidden="true">
    {#each BLACK_PIECES as k (k)}<i class={k} data-p={k}></i>{/each}
  </div>
  <button type="button" class="gear" data-p="gear" aria-label="Rayı düzenle" aria-expanded={phase === 'panel'} onclick={togglePanel}>
    <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linejoin="round" aria-hidden="true">
      <circle cx="12" cy="12" r="3" /><path d="M12 3.2l1.9 2.5 3-.6.6 3 2.9 1.2-1.3 2.7 1.3 2.7-2.9 1.2-.6 3-3-.6L12 20.8l-1.9-2.5-3 .6-.6-3-2.9-1.2L4.9 12 3.6 9.3l2.9-1.2.6-3 3 .6z" />
    </svg>
  </button>
  <div class="rings" data-p="rings" style:--top="{cell.top}px" style:--gap="{cell.gap}px">
    {#each rings as ring, i (ring.id)}
      <button type="button" class="ring" class:hot={ring.hot} data-id={ring.id} aria-label={ring.label} style:--c={ring.color} style:top="{cellTop(rail, i, cell.h)}px" style:height="{cell.h}px" onclick={() => press(ring.id)}>
        <span class="o"><Ring empty={ring.fill === null}>{@render center(ring, false)}</Ring></span>
        <span class="top" data-t>{ring.top}</span>
        {#if ring.below !== undefined}<span class="below" data-t>{ring.below}</span>{/if}
      </button>
    {/each}
  </div>
  <div class="card" data-p="card" style:height="{cardHeight}px">
    {#each rings as { id, color, card } (id)}
      <div class="face" class:on={active === id} data-id={id} style:--c={color} style:padding-top="{12 + (cardHeight - CARD.h) / 2}px">
        <div class="name" class:wait={card.wait} data-l>
          <span>{card.title}</span>
          <button type="button" class="pin" aria-label="Kartı açık tut" aria-pressed={pinned} onclick={pin}>
            <svg width="13" height="13" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path class="head" d="M5.5 1.8h5l-.8 5 2.3 2.4H4l2.3-2.4z" /><path d="M8 9.4v5" /></svg>
          </button>
        </div>
        <div class="values" data-l>
          {#each card.values as v, k (k)}<span><b class:low={v.low}>{v.text}</b>{#if v.unit}<small>{v.unit}</small>{/if}</span>{/each}
        </div>
        <small class="foot" data-l>{card.foot}</small>
      </div>
    {/each}
  </div>
  <section class="panel" data-p="panel" aria-label="Rayı düzenle" style:height="{panel.h}px">
    <div class="sheet" bind:this={sheet}>
      {#if paneled}<Panel {kind} {rows} {faces} {face} {notes} {center} {change} {leave} {settings} {hold} close={toRail} />{/if}
    </div>
  </section>
  <i class="dot" class:wait={waiting} data-p="dot"></i>
</main>

<style>
  .stage {
    /* Ray her temada siyahtır: yazıları da temadan bağımsız. */
    --text: #e8e8ec;
    --text-2: #b1b6c4;
    --text-3: #8c92a4;
    /* Düğmelerin kayma ve dönme süresi çarpanı; "Az" ve "Kapalı"da yer değiştirme oynatılmaz. */
    --glide: 1;
    position: absolute;
    top: 0;
    width: 0;
    height: 0;
    font-family: var(--font, system-ui, sans-serif);
    color: var(--text);
    user-select: none;
  }
  .stage.right {
    right: 0;
  }
  .stage.left {
    left: 0;
  }
  .stage[data-phase='off'] {
    display: none;
  }
  .stage:not([data-motion='full']) {
    --glide: 0;
  }
  button {
    margin: 0;
    padding: 0;
    border: 0;
    background: none;
    color: inherit;
    font: inherit;
    cursor: pointer;
  }
  [data-p] {
    will-change: transform;
  }

  /* Siyah gövde: kareler 100 px'ten ölçeklenir, köşeler yalnız eşit ölçeklenir (spring.ts). Sol kenarda aynalanır. */
  .black {
    position: absolute;
    left: 0;
    top: 0;
  }
  .left .black {
    transform: scaleX(-1);
  }
  .black i {
    position: absolute;
    left: 0;
    top: 0;
    width: 100px;
    height: 100px;
    background: #000;
    transform-origin: 0 0;
  }
  .black :is(.tl, .bl, .ctl, .cbl, .up, .down, .cup, .cdown) {
    width: 16px;
    height: 16px;
  }
  .black :is(.tl, .ctl) {
    border-top-left-radius: 16px;
  }
  .black :is(.bl, .cbl) {
    border-bottom-left-radius: 16px;
  }
  .black :is(.up, .cup) {
    background: radial-gradient(circle at 0 0, transparent 15.5px, #000 16px);
    transform-origin: 100% 100%;
  }
  .black :is(.down, .cdown) {
    background: radial-gradient(circle at 0 100%, transparent 15.5px, #000 16px);
    transform-origin: 100% 0;
  }

  /* İçerikler kenara yaslıdır; nereye kadar açılacaklarını transform söyler. */
  .rings,
  .card,
  .panel,
  .gear,
  .dot {
    position: absolute;
    top: 0;
  }
  .right :is(.rings, .card, .panel) {
    right: 0;
  }
  .left :is(.rings, .card, .panel) {
    left: 0;
  }

  .dot {
    width: 6px;
    height: 6px;
    margin: -3px;
    border-radius: 50%;
    background: #fff;
    pointer-events: none;
  }
  .dot.wait {
    background: var(--amber);
  }

  .gear {
    width: 40px;
    height: 40px;
    margin: -20px;
    border-radius: 50%;
    background: #000;
    color: #fff;
    display: grid;
    place-items: center;
    pointer-events: none;
  }
  .right :is(.gear, .dot) {
    right: 0;
  }
  .left :is(.gear, .dot) {
    left: 0;
  }
  .gear::before {
    content: '';
    position: absolute;
    inset: 0;
    border-radius: 50%;
    background: #fff;
    opacity: 0;
    transition: opacity 150ms;
  }
  .gear svg {
    transition: transform calc(200ms * var(--glide)) cubic-bezier(0.2, 0.8, 0.2, 1);
  }
  .live .gear {
    pointer-events: auto;
  }
  .live .gear:hover::before {
    opacity: 0.11;
  }
  .live .gear:hover svg {
    transform: rotate(30deg);
  }

  .rings {
    width: 64px;
  }
  .ring {
    position: absolute;
    left: 0;
    width: 64px;
    display: flex;
    flex-direction: column;
    align-items: center;
    opacity: 0;
    pointer-events: none;
  }
  [data-phase='rail'] .ring {
    pointer-events: auto;
  }
  .o {
    --d: 44px;
    --b: 3.5px;
    flex: none;
    width: 44px;
    height: 44px;
    /* Yeri sabit: altındaki ikinci satır sonradan gelince halka oynamaz. */
    margin: var(--top) 0 var(--gap);
    transition: transform calc(140ms * var(--glide)) cubic-bezier(0.2, 0.8, 0.2, 1);
  }
  .ring:active > .o {
    transform: scale(0.93);
  }
  .top {
    font-size: 12px;
    font-weight: 600;
    line-height: 15px;
    font-variant-numeric: tabular-nums;
  }
  .below {
    max-width: 62px;
    margin-top: 3px;
    font-size: 12px;
    line-height: 14px;
    font-variant-numeric: tabular-nums;
    color: var(--text-2);
    white-space: nowrap;
    /* Yalnız enden kesilir; harflerin kuyruğu görünsün. */
    overflow-x: clip;
    text-overflow: ellipsis;
  }
  .hot .below {
    color: var(--red);
  }

  .card {
    width: 200px;
    overflow: hidden;
    pointer-events: none;
  }
  .face {
    position: absolute;
    inset: 0;
    box-sizing: border-box;
    padding: 12px 8px 0 16px;
    opacity: 0;
  }
  [data-phase='rail'] .face.on {
    pointer-events: auto;
  }
  .name {
    display: flex;
    align-items: center;
    height: 18px;
    font-size: 13px;
    font-weight: 600;
    white-space: nowrap;
  }
  .name > span {
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .name.wait {
    color: var(--amber);
  }
  .pin {
    flex: none;
    margin: -3px 0 -3px auto;
    width: 24px;
    height: 24px;
    border-radius: 8px;
    display: grid;
    place-items: center;
    color: var(--text-3);
  }
  .pin:hover {
    background: rgb(255 255 255 / 0.1);
    color: var(--text);
  }
  .pin[aria-pressed='true'] {
    color: var(--c);
  }
  .pin[aria-pressed='true'] .head {
    fill: currentColor;
  }
  .values {
    display: flex;
    gap: 18px;
    margin-top: 3px;
    white-space: nowrap;
  }
  .values span {
    display: flex;
    align-items: baseline;
    gap: 5px;
  }
  .values b {
    font-size: 20px;
    font-weight: 600;
    line-height: 24px;
    letter-spacing: -0.01em;
    font-variant-numeric: tabular-nums;
  }
  .values .low {
    color: var(--red);
  }
  .card small {
    font-size: 11px;
    color: var(--text-3);
  }
  .foot {
    display: block;
    margin-top: 3px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .panel {
    width: 300px;
    visibility: hidden;
    /* Kapanırken içerik söndükten sonra gizlenir. */
    transition: visibility 0s 90ms;
  }
  [data-phase='panel'] .panel {
    visibility: visible;
    transition: none;
  }
  .sheet {
    height: 100%;
    opacity: 0;
  }
</style>
