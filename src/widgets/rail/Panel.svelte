<script lang="ts">
  // Raydaki dişlinin paneli: hangi halkalar, hangi sırayla, ortalarında ne olsun, çentikte ne açılsın. Değişiklik hemen
  // uygulanır; kaydet düğmesi yok. Kapalı olduğu için seçilemeyenin nedeni en altta yazar.
  import type { Snippet } from 'svelte';
  import type { DrawerKind } from '../../lib/types';
  import { wd } from '../data-core.svelte';
  import { OPENS, usable, type RailChange, type RailKind, type RailNote, type RingView, type RowView } from './kinds';
  import { NOTE, ROW } from './layout';

  interface Props {
    kind: RailKind;
    rows: RowView[];
    faces: readonly (readonly [id: string, name: string])[];
    face: string;
    notes: RailNote[];
    center: Snippet<[RingView, boolean]>;
    change: (next: RailChange) => void;
    /** Çentikte başka bir şey seçildi. */
    leave: (kind: DrawerKind) => void;
    /** Açıklamadaki bağlantı: Ayarlar'ın o sayfası. */
    settings: (page: RailNote['page']) => void;
    /** Sürüklerken ray açık tutulur. */
    hold: (on: boolean) => void;
    close: () => void;
  }
  let { kind, rows, faces, face, notes, center, change, leave, settings, hold, close }: Props = $props();

  const ids = $derived(rows.map(r => r.ring.id));
  /** Ekrandaki sıra değişince satırlar yeniden kurulmasın (kayma hareketi kesilir): sabit sırayla çizilir, yerlerini transform söyler. */
  const still = $derived([...rows].sort((a, b) => (a.ring.id < b.ring.id ? -1 : 1)));
  /** Tutulan satır: üst kenarı ve üstünde durduğu sıra. */
  let held = $state<{ id: string; pointer: number; grab: number; y: number; at: number } | null>(null);
  const order = $derived.by(() => {
    if (!held) return ids;
    const rest = ids.filter(id => id !== held!.id);
    return [...rest.slice(0, held.at), held.id, ...rest.slice(held.at)];
  });
  const alone = $derived(rows.filter(r => r.on).length === 1);

  const save = (list: readonly string[], on = (r: RowView) => r.on) => change({ rings: list.map(id => ({ id, on: on(rows.find(r => r.ring.id === id)!) })) });
  const toggle = (id: string) => save(ids, r => (r.ring.id === id ? !r.on : r.on));

  function down(e: PointerEvent, id: string): void {
    if (e.button !== 0 || held) return;
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
    const at = ids.indexOf(id);
    held = { id, pointer: e.pointerId, grab: e.clientY - at * ROW, y: at * ROW, at };
    hold(true);
  }
  function move(e: PointerEvent): void {
    if (e.pointerId !== held?.pointer) return;
    held.y = Math.min(Math.max(e.clientY - held.grab, 0), (ids.length - 1) * ROW);
    held.at = Math.round(held.y / ROW);
  }
  function up(e: PointerEvent): void {
    if (e.pointerId !== held?.pointer) return;
    const next = order;
    held = null;
    hold(false);
    if (e.type === 'pointerup' && next.join() !== ids.join()) save(next);
  }

  const modules = $derived({ agents: wd.agentsOn, system: wd.systemOn });
</script>

<div class="in">
  <h2>
    Rayda görünenler
    <button type="button" class="x" aria-label="Kapat" onclick={close}>
      <svg width="11" height="11" viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" aria-hidden="true"><path d="M2 2l8 8M10 2l-8 8" /></svg>
    </button>
  </h2>
  <div class="list" style:height="{rows.length * ROW}px">
    {#each still as row (row.ring.id)}
      {@const id = row.ring.id}
      <div class="li" class:held={held?.id === id} style:transform="translateY({held?.id === id ? held.y : order.indexOf(id) * ROW}px)">
        <!-- svelte-ignore a11y_no_static_element_interactions -->
        <span class="grip" onpointerdown={e => down(e, id)} onpointermove={move} onpointerup={up} onpointercancel={up}>
          <svg width="8" height="14" viewBox="0 0 8 14" fill="currentColor" aria-hidden="true">{#each [2, 7, 12] as y (y)}<circle cx="1.5" cy={y} r="1.3" /><circle cx="6.5" cy={y} r="1.3" />{/each}</svg>
        </span>
        <span class="ic">{@render center(row.ring, true)}</span>
        <span class="tx"><b>{row.name}</b><small>{row.note}</small></span>
        <button type="button" class="sw" role="switch" aria-checked={row.on} aria-label={row.name} disabled={row.on && alone} onclick={() => toggle(id)}></button>
      </div>
    {/each}
  </div>
  <p>{alone ? 'Rayda en az bir halka kalır.' : 'Sırayı değiştirmek için tutup sürükle.'}</p>
  {#if faces.length}
    <div class="look line">
      <span>Görünüm</span>
      <span class="seg" role="radiogroup" aria-label="Görünüm">
        {#each faces as [id, name] (id)}<button type="button" role="radio" aria-checked={face === id} onclick={() => change({ face: id })}>{name}</button>{/each}
      </span>
    </div>
  {/if}
  <div class="look">
    <span>Çentikte ne açılsın</span>
    <span class="seg" role="radiogroup" aria-label="Çentikte ne açılsın">
      {#each OPENS as { id, name } (id)}<button type="button" role="radio" aria-checked={id === kind} disabled={!usable(id, modules)} onclick={() => id !== kind && leave(id)}>{name}</button>{/each}
    </span>
  </div>
  {#if notes.length}
    <div class="notes">
      {#each notes as n (n.text)}<small style:height="{NOTE}px">{#if n.name}<b>{n.name}:</b>&nbsp;{/if}{n.text}&nbsp;<button type="button" class="link" onclick={() => settings(n.page)}>{n.link}</button></small>{/each}
    </div>
  {/if}
</div>

<style>
  .in {
    box-sizing: border-box;
    height: 100%;
    padding: 16px 14px 0 18px;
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
  h2 {
    display: flex;
    align-items: center;
    justify-content: space-between;
    height: 28px;
    margin: 0 0 6px;
    font-size: 14px;
    font-weight: 600;
  }
  .x {
    width: 28px;
    height: 28px;
    border-radius: 50%;
    background: rgb(255 255 255 / 0.09);
    display: grid;
    place-items: center;
  }
  .x:hover {
    background: rgb(255 255 255 / 0.17);
  }

  .list {
    position: relative;
  }
  .li {
    position: absolute;
    inset: 0 0 auto;
    height: 56px;
    display: flex;
    align-items: center;
    gap: 11px;
    transition: transform calc(200ms * var(--glide)) cubic-bezier(0.2, 0.8, 0.2, 1);
  }
  .li.held {
    transition: none;
    z-index: 1;
    background: #16171c;
    border-radius: 12px;
  }
  .grip {
    flex: none;
    width: 22px;
    height: 40px;
    margin-left: -8px;
    display: grid;
    place-items: center;
    color: var(--text-3);
    cursor: grab;
    touch-action: none;
  }
  .held .grip {
    cursor: grabbing;
  }
  .ic {
    position: relative;
    flex: none;
    width: 28px;
    height: 28px;
    margin-right: 2px;
    display: grid;
    place-items: center;
  }
  .tx {
    flex: 1;
    min-width: 0;
    display: grid;
  }
  .tx b {
    font-size: 13px;
    font-weight: 600;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .tx small {
    font-size: 11.5px;
    line-height: 14px;
    color: var(--text-3);
    display: -webkit-box;
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    overflow: hidden;
  }

  .sw {
    position: relative;
    flex: none;
    width: 38px;
    height: 22px;
    border-radius: 11px;
    background: rgb(255 255 255 / 0.17);
    transition: background 140ms;
  }
  .sw::after {
    content: '';
    position: absolute;
    left: 3px;
    top: 3px;
    width: 16px;
    height: 16px;
    border-radius: 50%;
    background: #fff;
    transition: transform calc(160ms * var(--glide)) cubic-bezier(0.2, 0.8, 0.2, 1);
  }
  .sw[aria-checked='true'] {
    background: var(--accent);
  }
  .sw[aria-checked='true']::after {
    transform: translateX(16px);
  }
  button:disabled {
    opacity: 0.45;
    cursor: default;
  }

  p {
    margin: 8px 0 0;
    font-size: 11.5px;
    line-height: 17px;
    color: var(--text-3);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .notes {
    display: grid;
    margin-top: 5px;
  }
  .notes small {
    font-size: 11.5px;
    line-height: 20px;
    color: var(--text-3);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .notes b {
    font-weight: 600;
    color: var(--text-2);
  }
  .link {
    color: color-mix(in srgb, var(--accent) 55%, #fff);
  }
  .link:hover {
    text-decoration: underline;
  }
  .look {
    display: grid;
    gap: 7px;
    margin-top: 12px;
    font-size: 13px;
    line-height: 17px;
    font-weight: 600;
  }
  .look.line {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }
  .seg {
    display: flex;
    padding: 2px;
    border-radius: 10px;
    background: rgb(255 255 255 / 0.07);
  }
  .seg button {
    flex: 1;
    height: 28px;
    border-radius: 8px;
    font-size: 12.5px;
    font-weight: 400;
    color: var(--text-2);
    white-space: nowrap;
  }
  .look.line .seg button {
    flex: none;
    padding: 0 13px;
  }
  .seg button[aria-checked='true'] {
    background: rgb(255 255 255 / 0.16);
    color: #fff;
  }
</style>
