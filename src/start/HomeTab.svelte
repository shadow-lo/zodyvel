<script lang="ts">
  // Başlat sekmesi: sabitlenen uygulamalar ve (Alttan ada'da) karo alanı. Sabitler sürüklenerek sıralanır; öbürleri
  // yerlerine kayar (FLIP, yalnız transform). Düzenlenirken uygulamaların yerine widget listesi gelir, menü büyümez.
  import { tick } from 'svelte';
  import { flip, play, snap } from '../dock/flip';
  import type { MotionLevel } from '../lib/motion';
  import AppIcon from './AppIcon.svelte';
  import WidgetList from './WidgetList.svelte';
  import WidgetZone from './WidgetZone.svelte';
  import type { Board } from './board.svelte';
  import { openApp } from './data.svelte';
  import { moveId, nearest, PINS_SHOWN, type Feeds, type Pin } from './model';
  import type { WidgetId } from './widgets';

  interface Props {
    look: 'island' | 'band';
    pins: readonly Pin[];
    board: Board;
    /** Açık modüller. */
    on: Feeds;
    feeds: Feeds;
    motion: MotionLevel;
    onorder: (ids: string[]) => void;
    onmenu: (e: MouseEvent, app: Pin) => void;
    onask: () => void;
    onwidget: (e: MouseEvent, id?: WidgetId) => void;
    onapps: () => void;
  }
  let { look, pins, board, on, feeds, motion, onorder, onmenu, onask, onwidget, onapps }: Props = $props();

  /** Bu kadar oynamadan basış tıklamadır. */
  const DRAG_FROM = 6;

  let grid = $state<HTMLElement>();
  /** Sürüklenirken geçici sıra. */
  let order = $state<string[] | null>(null);
  let held = $state<string | null>(null);
  let press: { id: string; x: number; y: number; el: HTMLElement; dx: number; dy: number } | null = null;
  let dropped = false;

  const shown = $derived(pins.slice(0, PINS_SHOWN[look]));
  const list = $derived(order ? order.map(id => shown.find(p => p.id === id)).filter(p => p !== undefined) : shown);
  /** Alan "Boş kalsın" ile kapandı: uygulamalar ortalanır. */
  const bare = $derived(look === 'island' && !board.editing && board.hidden && !board.ids.length);

  function follow(e: PointerEvent) {
    if (!press || !grid) return;
    const base = grid.getBoundingClientRect();
    const { el, dx, dy } = press;
    el.style.transform = `translate(${e.clientX - base.left - dx - el.offsetLeft}px, ${e.clientY - base.top - dy - el.offsetTop}px) scale(1.04)`;
  }

  function down(e: PointerEvent, id: string) {
    dropped = false;
    if (e.button !== 0) return;
    const el = e.currentTarget as HTMLElement;
    const r = el.getBoundingClientRect();
    press = { id, x: e.clientX, y: e.clientY, el, dx: e.clientX - r.left, dy: e.clientY - r.top };
  }

  async function move(e: PointerEvent) {
    if (!press || !grid) return;
    if (!held) {
      if (Math.hypot(e.clientX - press.x, e.clientY - press.y) < DRAG_FROM) return;
      press.el.setPointerCapture(e.pointerId);
      held = press.id;
      order = shown.map(p => p.id);
      await tick();
      if (!press) return;
    }
    follow(e);
    const base = grid.getBoundingClientRect();
    const spots = [...grid.querySelectorAll<HTMLElement>('.pin')].filter(el => el.offsetWidth).map(el => ({ x: el.offsetLeft + el.offsetWidth / 2, y: el.offsetTop + el.offsetHeight / 2 }));
    const half = { x: press.el.offsetWidth / 2, y: press.el.offsetHeight / 2 };
    const to = nearest(spots, { x: e.clientX - base.left - press.dx + half.x, y: e.clientY - base.top - press.dy + half.y });
    if (!order || order.indexOf(held) === to) return;
    const before = snap(grid);
    order = moveId(order, held, to);
    await tick();
    if (!grid || !press) return;
    follow(e);
    flip(grid, before, motion);
  }

  function up(cancel = false) {
    const p = press;
    press = null;
    if (!p || !held) return;
    dropped = true;
    const from = p.el.style.transform;
    p.el.style.transform = '';
    const next = order;
    held = null;
    if (!cancel && next && next.join('\n') !== shown.map(x => x.id).join('\n')) onorder([...next, ...pins.slice(shown.length).map(x => x.id)]);
    order = null;
    void tick().then(() => play(p.el, [{ transform: cancel ? 'none' : from }, { transform: 'none' }], 200, motion));
  }

  function click(id: string) {
    if (dropped) return void (dropped = false);
    void openApp(id);
  }
</script>

<svelte:window onpointermove={e => void move(e)} onpointerup={() => up()} onpointercancel={() => up(true)} />

<div class="home {look}" class:bare>
  {#if board.editing}
    <WidgetList {look} {board} {on} />
  {:else if list.length}
    <div class="pins" bind:this={grid} role="group" aria-label="Sabitlenen uygulamalar">
      {#each list as p (p.id)}
        <button class="pin" class:held={held === p.id} data-nav data-k={held === p.id ? undefined : p.id} onpointerdown={e => down(e, p.id)} onclick={() => click(p.id)} oncontextmenu={e => onmenu(e, p)}>
          <span class="pic"><AppIcon id={p.id} name={p.name} size={look === 'band' ? 48 : 46} /></span>
          <span class="name s-cut">{p.name}</span>
        </button>
      {/each}
    </div>
  {:else}
    <div class="none"><p>Sık açtığın uygulamaları buraya sabitleyebilirsin.</p><button class="s-btn" data-nav onclick={onapps}>Uygulamaları göster</button></div>
  {/if}
  {#if look === 'island'}<WidgetZone zone="island" {board} {feeds} {onask} onmenu={onwidget} />{/if}
</div>

<style>
  .home {
    flex: 1;
    min-width: 0;
    min-height: 0;
    display: flex;
    flex-direction: column;
    gap: 12px;
    container-type: inline-size;
  }
  .pins {
    position: relative;
    display: grid;
    grid-template-columns: repeat(6, minmax(0, 1fr));
    gap: 4px;
  }
  .band .pins {
    grid-template-columns: repeat(7, minmax(0, 1fr));
    gap: 10px 4px;
    margin: auto 0;
  }
  .bare .pins {
    margin: auto 0;
    row-gap: 22px;
  }
  .pin {
    min-width: 0;
    padding: 12px 4px 9px;
    border-radius: 15px;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 8px;
    color: var(--text-2);
    font-size: 12.5px;
    touch-action: none;
  }
  .pin:hover,
  .pin:focus-visible {
    background: var(--surface);
    color: var(--text);
  }
  .name {
    max-width: 100%;
  }
  .pic {
    transition: transform 0.22s var(--spring);
  }
  .pin:hover .pic {
    transform: translateY(-3px) scale(1.05);
  }
  .pin:active .pic {
    transform: scale(0.93);
  }
  .pin.held {
    z-index: 2;
    background: var(--surface-3);
    color: var(--text);
  }
  .pin.held .pic {
    transform: none;
  }

  /* Dar ekranda beş sütun, iki satır. */
  @container (max-width: 659px) {
    .pins,
    .band .pins {
      grid-template-columns: repeat(5, minmax(0, 1fr));
    }
    .pin:nth-child(n + 11) {
      display: none;
    }
  }
  .none {
    flex: 1 0 auto;
    min-height: 150px;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 14px;
    color: var(--text-2);
    font-size: 14px;
  }
  /* İki sıra uygulamanın yüksekliği: karolar sabit yokken de aynı boyda kalır. */
  .island:not(.bare) .none {
    flex: none;
    height: 188px;
  }
  .none p {
    margin: 0;
  }
</style>
