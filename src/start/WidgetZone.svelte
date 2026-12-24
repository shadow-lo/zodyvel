<script lang="ts">
  // Bir karo alanı: Alttan adada 6x2, Bandın kenarlarında 2x3. Yeri CSS ızgarası bulur, widgets.ts `place` aynı kuralı
  // hesaplar. Düzenlenirken karolar sürüklenir, boylanır, kaldırılır; içleri tıklanmaz.
  import StartIcon from './StartIcon.svelte';
  import WidgetBody from './WidgetBody.svelte';
  import type { Board } from './board.svelte';
  import type { Feeds } from './model';
  import { free, GRID, nameOf, SIZES, SPAN, type WidgetId, type ZoneId } from './widgets';

  interface Props {
    zone: ZoneId;
    board: Board;
    feeds: Feeds;
    onask: () => void;
    onmenu: (e: MouseEvent, id?: WidgetId) => void;
  }
  let { zone, board, feeds, onask, onmenu }: Props = $props();

  const tiles = $derived(board.zones[zone] ?? []);
  const { cols, rows } = $derived(GRID[zone]);

  function keys(e: KeyboardEvent, id: WidgetId) {
    if (e.target !== e.currentTarget || e.ctrlKey || e.altKey || e.metaKey) return;
    if (!board.key(e.key, id)) return;
    e.preventDefault();
    e.stopPropagation();
  }
</script>

{#if tiles.length || board.editing}
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="zone" class:edit={board.editing} data-zone={zone} style:--cols={cols} style:--rows={rows} oncontextmenu={e => !board.editing && e.target === e.currentTarget && onmenu(e)}>
    {#each tiles as t (t.id)}
      {@const [w, h] = SPAN[t.size]}
      {#if board.editing}
        <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions, a11y_click_events_have_key_events -->
        <div
          class="tile"
          class:sel={board.selected === t.id}
          class:gone={board.drag?.id === t.id}
          data-w={t.id}
          data-k="w-{t.id}"
          style:grid-column="span {w}"
          style:grid-row="span {h}"
          role="group"
          tabindex="0"
          aria-label="{nameOf(t.id)}, boy {t.size}. Oklar taşır, artı ve eksi boyunu değiştirir, Delete kaldırır."
          onpointerdown={e => board.press(e, t.id, 'tile')}
          onclick={() => board.select(t.id)}
          onkeydown={e => keys(e, t.id)}
        >
          <div class="in" inert><WidgetBody id={t.id} size={t.size} {feeds} {onask} /></div>
          <span class="frame"></span>
          <button class="x" tabindex="-1" aria-label="{nameOf(t.id)}: kaldır" onpointerdown={e => e.stopPropagation()} onclick={e => (e.stopPropagation(), board.remove(t.id))}><StartIcon name="close" size={12} /></button>
          {#if board.selected === t.id && !board.drag}
            <span class="sizes" role="group" aria-label="{nameOf(t.id)}: boy">
              {#each SIZES as s (s)}
                {@const ok = board.can(t.id, s)}
                <button class:on={s === t.size} aria-pressed={s === t.size} disabled={!ok} title={ok ? undefined : 'Yer yok'} onpointerdown={e => e.stopPropagation()} onclick={e => (e.stopPropagation(), board.resize(t.id, s))}>{s}</button>
              {/each}
            </span>
          {/if}
          <i class="grip" aria-hidden="true" onpointerdown={e => (e.stopPropagation(), e.preventDefault(), board.press(e, t.id, 'grip'))}></i>
        </div>
      {:else}
        <div class="tile" data-w={t.id} data-k="w-{t.id}" style:grid-column="span {w}" style:grid-row="span {h}" role="group" aria-label={nameOf(t.id)} oncontextmenu={e => onmenu(e, t.id)}>
          <div class="in"><WidgetBody id={t.id} size={t.size} {feeds} {onask} /></div>
        </div>
      {/if}
    {/each}
    {#if board.editing}{#each { length: free(zone, tiles) } as _, i (i)}<span class="hole" aria-hidden="true"><StartIcon name="plus" /></span>{/each}{/if}
  </div>
{:else if !board.hidden}
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="s-card empty" oncontextmenu={e => onmenu(e)}>
    <p>Buraya kendi widget’larını koyabilirsin.</p>
    <div>
      <button class="s-btn main" data-nav onclick={() => board.edit()}>Widget ekle</button>
      <button class="s-btn" data-nav onclick={() => board.hide()}>Boş kalsın</button>
    </div>
  </div>
{/if}

<style>
  .zone {
    position: relative;
    flex: 1;
    min-width: 0;
    min-height: 0;
    display: grid;
    grid-template-columns: repeat(var(--cols), minmax(0, 1fr));
    grid-template-rows: repeat(var(--rows), minmax(0, 1fr));
    grid-auto-flow: row dense;
    gap: 8px;
  }
  .tile {
    position: relative;
    min-width: 0;
    min-height: 0;
    padding: 13px 14px;
    border-radius: 16px;
    display: flex;
    background: var(--surface);
  }
  .in {
    flex: 1;
    min-width: 0;
    min-height: 0;
    display: flex;
    flex-direction: column;
  }
  .edit .tile {
    cursor: grab;
    touch-action: none;
  }
  .edit .in {
    overflow: hidden;
    opacity: 0.82;
  }
  .edit .sel > .in {
    opacity: 0.38;
  }
  .edit .gone {
    opacity: 0.25;
  }
  .tile:focus-visible {
    outline: none;
  }
  .frame {
    position: absolute;
    inset: 0;
    border-radius: inherit;
    box-shadow: inset 0 0 0 1px var(--wa-15);
    pointer-events: none;
  }
  .tile:hover .frame {
    box-shadow: inset 0 0 0 1px rgb(255 255 255 / 0.34);
  }
  .sel .frame,
  .tile:focus-visible .frame {
    box-shadow: inset 0 0 0 2px var(--accent);
  }
  .x {
    position: absolute;
    z-index: 2;
    top: 6px;
    right: 6px;
    width: 24px;
    height: 24px;
    border-radius: 50%;
    display: grid;
    place-items: center;
    background: #3a3d4a;
    color: #fff;
  }
  .x:hover {
    background: var(--st-error);
  }
  .sizes {
    position: absolute;
    z-index: 2;
    left: 50%;
    top: 50%;
    transform: translate(-50%, -50%);
    padding: 3px;
    border-radius: 11px;
    display: flex;
    gap: 2px;
    background: #2c2e3b;
    box-shadow: 0 6px 20px rgb(0 0 0 / 0.35);
  }
  .sizes button {
    min-width: 30px;
    height: 30px;
    border-radius: 8px;
    color: var(--text-2);
    font-size: 13px;
    font-weight: 600;
  }
  .sizes button:hover {
    background: var(--surface-2);
    color: var(--text);
  }
  .sizes .on,
  .sizes .on:hover {
    background: var(--text);
    color: var(--on-bright);
  }
  .sizes button:disabled {
    opacity: 0.3;
    pointer-events: none;
  }
  .grip {
    position: absolute;
    z-index: 2;
    right: -2px;
    bottom: -2px;
    width: 26px;
    height: 26px;
    cursor: nwse-resize;
    touch-action: none;
  }
  .grip::after {
    content: '';
    position: absolute;
    right: 7px;
    bottom: 7px;
    width: 13px;
    height: 13px;
    border: solid var(--accent);
    border-width: 0 3.5px 3.5px 0;
    border-radius: 0 0 8px;
  }
  .hole {
    border-radius: 14px;
    display: grid;
    place-items: center;
    box-shadow: inset 0 0 0 1px var(--wa-9);
    color: var(--text-3);
  }
  .empty {
    flex: 1;
    padding: 14px;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 12px;
    color: var(--text-2);
    font-size: 13.5px;
    text-align: center;
  }
  .empty p {
    margin: 0;
  }
  .empty div {
    display: flex;
    flex-wrap: wrap;
    justify-content: center;
    gap: 8px;
  }
</style>
