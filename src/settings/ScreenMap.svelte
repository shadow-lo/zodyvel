<script lang="ts" module>
  import type { Screen } from '../widgets/layout';

  /** Rust `widgets_map`: ekran ve çentiğin durabileceği alan (mantıksal px, ekranın üstüne göre). */
  export type MapScreen = Screen & { top: number; bottom: number };
  export interface NotchAt {
    side: 'left' | 'right';
    y: number;
  }
  /** Çentik ile alanın sınırı arası (Rust notch.rs MARGIN). */
  const MARGIN = 16;

  /** Çentiğin ortası: ekranın yüzdesinden mantıksal px'e, alanın içinde (Rust `Config::place` ile aynı kural). */
  export function notchCenter(s: MapScreen, y: number, h: number): number {
    const top = Math.max(Math.min((s.h / s.scale) * (y / 100) - h / 2, s.bottom - MARGIN - h), s.top + MARGIN);
    return top + h / 2;
  }
  /** Tersi: görünen yer, 0,1'lik yüzde olarak. */
  export function notchPercent(s: MapScreen, center: number, h: number): number {
    const y = (center / (s.h / s.scale)) * 100;
    return Math.round((notchCenter(s, Math.min(100, Math.max(0, y)), h) / (s.h / s.scale)) * 1000) / 10;
  }
  /** "\\.\DISPLAY2" → "Ekran 2". */
  export const screenName = (s: Screen, i: number) => `Ekran ${/(\d+)$/.exec(s.id)?.[1] ?? i + 1}`;
</script>

<script lang="ts">
  // Ayarlar'daki küçük ekran modeli: takılı ekranlar, üstlerinde masaüstü widget'ları ve kenar çentiği. Yerleşim
  // kuralları masaüstüyle aynı işlevlerden gelir (widgets/layout.ts land ve nudge); burada yalnız ölçek farklıdır.
  // Kayıt ve veri Widget.svelte ve Centik.svelte'te. Zamanlayıcı ve boşta animasyon yok; hareket yalnız transform/opacity.
  import { land, nudge, toCss, type Box, type Dir, type Guide, type Landing, type Place } from '../widgets/layout';
  import { WIDGET_NAMES, type WidgetId } from '../widgets/model';
  import { WIDGET_ICONS } from '../widgets/icons';
  import Icon from './Icon.svelte';

  interface Props {
    screens: readonly MapScreen[];
    places: readonly Place[];
    /** Widget'ların yeri: masaüstü ya da kenardaki çentik. */
    mode: 'desktop' | 'notch';
    selected: WidgetId | null;
    /** null: kenar çentiği kapalı. `height` gerçek boyu (mantıksal px). */
    notch: (NotchAt & { height: number }) | null;
    glide: boolean;
    select: (id: WidgetId) => void;
    /** `soon`: klavye; art arda basışlar tek kayıtta birleşir. */
    place: (next: Place, soon: boolean) => void;
    remove: (id: WidgetId) => void;
    /** 'live' sürerken, 'done' bırakınca, 'soon' klavyeyle; null: vazgeçildi. */
    turn: (at: NotchAt | null, how: 'live' | 'done' | 'soon') => void;
    say: (text: string) => void;
  }
  let { screens, places, mode, selected, notch, glide, select, place, remove, turn, say }: Props = $props();

  /** Bu kadar oynamadan sürükleme sayılmaz (CSS px). */
  const SLOP = 4;
  /** Hizaya oturma payı, modelde (CSS px). */
  const MAGNET = 4;
  const MAX_H = 360;

  let root = $state<HTMLElement>();
  let width = $state(0);
  const area = $derived({ w: Math.max(1, ...screens.map(s => s.x + s.w)), h: Math.max(1, ...screens.map(s => s.y + s.h)) });
  /** Modelin bir CSS pikseli kaç fiziksel piksel; layout.ts'te pencere ölçeğinin yerine geçer. */
  const unit = $derived(area.w / Math.max(1, width));
  const screenOf = (id: string) => screens.find(s => s.id === id) ?? screens[0]!;
  const main = $derived(Math.max(0, screens.findIndex(s => s.primary)));
  const inert = $derived(mode !== 'desktop');

  /** Model yeniden ölçeklenirken parçalar kaymaz, yerinde kalır. */
  let sized = $state(false);
  $effect(() => {
    void width;
    sized = false;
    const frame = requestAnimationFrame(() => (sized = true));
    return () => cancelAnimationFrame(frame);
  });

  const at = (b: Box, s: Screen) => toCss(b, s, unit);
  const move = (x: number, y: number) => `translate(${x}px, ${y}px)`;
  const line = (g: Guide): Box => (g.axis === 'x' ? { x: g.at, y: g.from, w: 0, h: g.to - g.from } : { x: g.from, y: g.at, w: g.to - g.from, h: 0 });

  // ── Widget sürükleme ──
  let press: { place: Place; pointer: number; x: number; y: number } | null = null;
  let live = $state<{ id: WidgetId; dx: number; dy: number; landing: Landing | null } | null>(null);

  function down(e: PointerEvent, p: Place): void {
    if (e.button !== 0 || press || inert) return;
    select(p.id);
    press = { place: p, pointer: e.pointerId, x: e.clientX, y: e.clientY };
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
  }
  function drag(e: PointerEvent): void {
    if (!press || e.pointerId !== press.pointer) return;
    const p = press.place;
    const dx = e.clientX - press.x;
    const dy = e.clientY - press.y;
    if (!live && Math.hypot(dx, dy) < SLOP) return;
    if (p.pinned) {
      press = null;
      say(`${WIDGET_NAMES[p.id]} sabitlenmiş. Taşımak için önce sabitlemeyi kaldır.`);
      return;
    }
    const s = screenOf(p.screen);
    const from = at(p, s);
    live = { id: p.id, dx, dy, landing: land(p.id, { ...from, x: from.x + dx, y: from.y + dy }, p, places, screens, unit, Math.max(7, (MAGNET * unit) / s.scale)) };
  }
  function drop(e: PointerEvent): void {
    if (!press || e.pointerId !== press.pointer) return;
    const was = live;
    press = null;
    live = null;
    if (!was || e.type !== 'pointerup') return;
    if (was.landing) place(was.landing.place, false);
    else say('O ekranda boş yer yok; widget eski yerinde kaldı.');
  }

  const DIRS: Record<string, Dir> = { ArrowLeft: 'left', ArrowRight: 'right', ArrowUp: 'up', ArrowDown: 'down' };
  function key(e: KeyboardEvent, p: Place): void {
    if (e.ctrlKey || e.altKey || e.metaKey) return;
    if (e.key === 'Delete') {
      e.preventDefault();
      remove(p.id);
      return;
    }
    const dir = DIRS[e.key];
    if (!dir) return;
    e.preventDefault();
    if (live) return;
    if (p.pinned) return say(`${WIDGET_NAMES[p.id]} sabitlenmiş. Taşımak için önce sabitlemeyi kaldır.`);
    const next = nudge(p, dir, places, screens, e.shiftKey ? 5 : 1);
    if (!next) return say('O yönde boş yer yok.');
    place(next, true);
    say(where(next));
  }
  const where = (p: Place) => {
    const i = screens.findIndex(s => s.id === p.screen);
    return `${WIDGET_NAMES[p.id]}: ${screens.length > 1 && i >= 0 ? `${screenName(screens[i]!, i)}, ` : ''}soldan ${Math.round(p.x)}, üstten ${Math.round(p.y)}`;
  };

  // ── Çentik ──
  let grab: { pointer: number; screen: MapScreen; from: number; center: number; moved: boolean; last: NotchAt } | null = null;
  let turning = $state(false);

  function notchDown(e: PointerEvent, s: MapScreen): void {
    if (e.button !== 0 || !notch || grab) return;
    grab = { pointer: e.pointerId, screen: s, from: e.clientY, center: notchCenter(s, notch.y, notch.height), moved: false, last: { side: notch.side, y: notch.y } };
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
  }
  function notchDrag(e: PointerEvent): void {
    if (!grab || !notch || !root || e.pointerId !== grab.pointer) return;
    const s = grab.screen;
    const x = (e.clientX - root.getBoundingClientRect().left) * unit;
    const side = x < s.x + s.w / 2 ? 'left' : 'right';
    const dy = e.clientY - grab.from;
    if (!grab.moved && Math.abs(dy) < SLOP && side === notch.side) return;
    grab.moved = turning = true;
    grab.last = { side, y: notchPercent(s, grab.center + (dy * unit) / s.scale, notch.height) };
    turn(grab.last, 'live');
  }
  function notchUp(e: PointerEvent): void {
    if (!grab || e.pointerId !== grab.pointer) return;
    const { moved, last } = grab;
    grab = null;
    turning = false;
    if (moved) turn(e.type === 'pointerup' ? last : null, 'done');
  }
  function notchKey(e: KeyboardEvent, s: MapScreen): void {
    if (!notch || grab || e.ctrlKey || e.altKey || e.metaKey) return;
    const step = e.shiftKey ? 5 : 1;
    const shown = notchPercent(s, notchCenter(s, notch.y, notch.height), notch.height);
    const to: Record<string, NotchAt> = {
      ArrowUp: { side: notch.side, y: shown - step },
      ArrowDown: { side: notch.side, y: shown + step },
      Home: { side: notch.side, y: 0 },
      End: { side: notch.side, y: 100 },
      ArrowLeft: { side: 'left', y: notch.y },
      ArrowRight: { side: 'right', y: notch.y },
    };
    const next = to[e.key];
    if (!next) return;
    e.preventDefault();
    const y = e.key === 'ArrowLeft' || e.key === 'ArrowRight' ? next.y : notchPercent(s, (next.y / 100) * (s.h / s.scale), notch.height);
    turn({ side: next.side, y }, 'soon');
  }
</script>

<div
  class="map"
  class:glide={glide && sized}
  class:dim={inert}
  bind:this={root}
  bind:clientWidth={width}
  style:aspect-ratio="{area.w} / {area.h}"
  style:max-width="{Math.round((MAX_H * area.w) / area.h)}px"
  role="group"
  aria-label="Ekran modeli"
>
  {#if width}
    {#each screens as s, i (s.id)}
      {@const b = { x: s.x / unit, y: s.y / unit, w: s.w / unit, h: s.h / unit }}
      <div class="screen" style:left="{b.x}px" style:top="{b.y}px" style:width="{b.w}px" style:height="{b.h}px">
        {#if screens.length > 1}<span>{screenName(s, i)}{s.primary ? ' · ana' : ''}</span>{/if}
      </div>
    {/each}

    {#if live?.landing}
      {@const s = screenOf(live.landing.place.screen)}
      {@const b = at(live.landing.place, s)}
      <i class="slot" style:width="{b.w}px" style:height="{b.h}px" style:transform={move(b.x, b.y)}></i>
      {#each live.landing.guides as g (g.axis + g.at)}
        {@const l = at(line(g), s)}
        <i class="guide {g.axis}" style:width="{l.w}px" style:height="{l.h}px" style:transform={move(l.x, l.y)}></i>
      {/each}
    {/if}

    {#each places as p (p.id)}
      {@const b = at(p, screenOf(p.screen))}
      {@const held = live?.id === p.id ? live : null}
      <button
        type="button"
        class="tile"
        class:held
        class:sel={selected === p.id && !inert}
        disabled={inert}
        aria-pressed={selected === p.id}
        aria-label="{where(p)}{p.pinned ? ', sabit' : ''}"
        title={WIDGET_NAMES[p.id]}
        style:width="{b.w}px"
        style:height="{b.h}px"
        style:transform={move(b.x + (held?.dx ?? 0), b.y + (held?.dy ?? 0))}
        onfocus={() => select(p.id)}
        onclick={() => select(p.id)}
        onpointerdown={e => down(e, p)}
        onpointermove={drag}
        onpointerup={drop}
        onpointercancel={drop}
        onkeydown={e => key(e, p)}
      >
        <span class="in">
          <Icon name={WIDGET_ICONS[p.id]} size={15} />
          <span class="name">{WIDGET_NAMES[p.id]}</span>
          {#if p.pinned}<span class="pin"><Icon name="pin" size={11} /></span>{/if}
        </span>
      </button>
    {/each}

    {#if notch}
      {#each screens as s, i (s.id)}
        {@const h = Math.max(26, (notch.height * s.scale) / unit)}
        {@const y = (s.y + notchCenter(s, notch.y, notch.height) * s.scale) / unit - h / 2}
        <div
          class="notch"
          class:left={notch.side === 'left'}
          class:held={turning}
          role="slider"
          tabindex={i === main ? 0 : -1}
          aria-hidden={i !== main}
          aria-orientation="vertical"
          aria-label="Çentik"
          aria-valuemin={0}
          aria-valuemax={100}
          aria-valuenow={Math.round(notch.y)}
          aria-valuetext="{notch.side === 'left' ? 'Sol' : 'Sağ'} kenar, yukarıdan yüzde {Math.round(notch.y)}"
          title="Çentik"
          style:height="{h}px"
          style:transform={move(notch.side === 'left' ? s.x / unit : (s.x + s.w) / unit - 10, y)}
          onpointerdown={e => notchDown(e, s)}
          onpointermove={notchDrag}
          onpointerup={notchUp}
          onpointercancel={notchUp}
          onkeydown={e => notchKey(e, s)}
        ></div>
      {/each}
    {/if}
  {/if}
</div>

<style>
  .map {
    position: relative;
    width: 100%;
    margin: 0 auto;
    user-select: none;
  }
  .screen {
    position: absolute;
    border-radius: 12px;
    border: 2px solid var(--bg);
    background:
      radial-gradient(80% 120% at 6% 0, color-mix(in oklab, var(--accent) 34%, transparent), transparent 66%),
      radial-gradient(75% 110% at 90% 100%, color-mix(in oklab, var(--accent-2) 16%, transparent), transparent 62%),
      color-mix(in oklab, var(--island) 84%, var(--accent));
  }
  .screen span {
    position: absolute;
    left: 0;
    right: 0;
    bottom: 6px;
    text-align: center;
    font-size: var(--fs-11);
    color: var(--text-2);
  }
  .tile,
  .slot,
  .guide,
  .notch {
    position: absolute;
    left: 0;
    top: 0;
  }
  .tile {
    padding: 0;
    border-radius: 8px;
    touch-action: none;
    cursor: grab;
  }
  .tile:disabled {
    cursor: default;
  }
  /* Taşınınca (masaüstünden de) yeni yerine kayar; sürüklerken fareyi doğrudan izler. */
  .glide .tile:not(.held),
  .glide .notch:not(.held) {
    transition: transform 160ms var(--ease);
  }
  .in {
    position: absolute;
    inset: 1px;
    display: grid;
    place-items: center;
    align-content: center;
    gap: 3px;
    border-radius: 7px;
    border: 1.5px solid var(--dock-line);
    background: var(--dock-tile);
    color: var(--accent-soft);
    overflow: hidden;
    container-type: size;
  }
  .tile:hover:not(:disabled) .in {
    border-color: color-mix(in oklab, var(--island) 45%, var(--accent));
  }
  .tile.sel .in {
    border-color: var(--accent);
  }
  .tile.held {
    z-index: 2;
    cursor: grabbing;
    opacity: 0.88;
  }
  .tile:focus-visible {
    z-index: 1;
    outline: 2px solid var(--accent);
    outline-offset: 1px;
  }
  .name {
    max-width: 100%;
    padding: 0 3px;
    font-size: var(--fs-11);
    font-weight: 600;
    line-height: 1.15;
    color: var(--text);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  @container (max-width: 46px) or (max-height: 36px) {
    .name {
      display: none;
    }
  }
  .pin {
    position: absolute;
    top: 3px;
    right: 3px;
    color: var(--accent);
  }
  .dim .tile {
    opacity: 0.35;
  }
  .slot {
    box-sizing: border-box;
    z-index: 1;
    border: 2px dashed var(--accent);
    border-radius: 8px;
    pointer-events: none;
  }
  .guide {
    z-index: 3;
    pointer-events: none;
  }
  .guide.x {
    border-left: 1px solid var(--accent-2);
  }
  .guide.y {
    border-top: 1px solid var(--accent-2);
  }
  .notch {
    z-index: 3;
    width: 10px;
    border-radius: 6px 0 0 6px;
    background: var(--accent);
    cursor: grab;
    touch-action: none;
  }
  .notch.left {
    border-radius: 0 6px 6px 0;
  }
  .notch.held {
    cursor: grabbing;
  }
  /* Tutma payı: ince çıkıntı kolay yakalansın. */
  .notch::after {
    content: '';
    position: absolute;
    inset: -5px -4px;
  }
  .notch:focus-visible {
    outline: 2px solid var(--text);
    outline-offset: 2px;
  }
</style>
