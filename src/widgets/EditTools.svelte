<script lang="ts">
  // Düzenleme kipinde widget'ın üstündeki araçlar: çerçeve, kaldır düğmesi, hazır boylar ve sekiz tutamak.
  // Masaüstü ve çekmece ortak kullanır; sürükleme hesabı onlardadır.
  import { SIZES, sizeName, type Box, type Grip, type SizeName } from './layout';

  interface Props {
    name: string;
    box: Box;
    busy?: boolean;
    grip: (e: PointerEvent, g: Grip) => void;
    size: (s: SizeName) => void;
    remove: () => void;
    /** Yerine sabitlendi mi; `pin` verilmezse (çekmece) raptiye yoktur. */
    pinned?: boolean;
    pin?: () => void;
    /** Bu boya yer var mı (masaüstünde çakışma engeli). */
    fits?: (s: SizeName) => boolean;
  }
  let { name, box, busy = false, grip, size, remove, pinned = false, pin, fits }: Props = $props();

  const GRIPS: readonly Grip[] = ['n', 's', 'e', 'w', 'ne', 'nw', 'sw', 'se'];
  const SHORT: Record<SizeName, string> = { s: 'S', m: 'M', l: 'L' };
  const current = $derived(sizeName(box));
  const keep = (e: PointerEvent) => e.stopPropagation();
</script>

<div class="frame" class:busy></div>
<!-- svelte-ignore a11y_no_static_element_interactions -->
{#if !pinned}{#each GRIPS as g (g)}<i class="grip {g}" onpointerdown={e => grip(e, g)}></i>{/each}{/if}
{#if busy}
  <span class="now">{Math.round(box.w)} × {Math.round(box.h)}</span>
{:else}
  <button type="button" class="x" onpointerdown={keep} onclick={remove} aria-label="{name}: kaldır" title="Kaldır">
    <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M7 7l10 10M17 7L7 17" /></svg>
  </button>
  {#if pin}
    <button type="button" class="x pin" class:on={pinned} onpointerdown={keep} onclick={pin} aria-pressed={pinned} aria-label="{name}: yerine sabitle" title={pinned ? 'Sabitlemeyi kaldır' : 'Yerine sabitle'}>
      <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M9 4h6l-1 6 3 3H7l3-3zM12 13v7" /></svg>
    </button>
  {/if}
  {#if !pinned}<div class="sizes" role="group" aria-label="{name}: boy">
    {#each Object.entries(SIZES) as [key, s] (key)}
      <button type="button" class:on={current === key} aria-pressed={current === key} disabled={fits && !fits(key as SizeName)} title="{s.title} ({s.w}×{s.h})" onpointerdown={keep} onclick={() => size(key as SizeName)}>{SHORT[key as SizeName]}</button>
    {/each}
  </div>{/if}
{/if}

<style>
  .frame {
    position: absolute;
    inset: 0;
    border-radius: var(--w-r);
    box-shadow: inset 0 0 0 1.5px color-mix(in srgb, var(--accent) 55%, transparent);
    pointer-events: none;
  }
  .frame.busy {
    box-shadow: inset 0 0 0 2px var(--accent);
  }
  .grip {
    position: absolute;
    touch-action: none;
  }
  .grip.n,
  .grip.s {
    left: 20px;
    right: 20px;
    height: 10px;
    cursor: ns-resize;
  }
  .grip.e,
  .grip.w {
    top: 20px;
    bottom: 20px;
    width: 10px;
    cursor: ew-resize;
  }
  .grip.n,
  .grip.ne,
  .grip.nw {
    top: -3px;
  }
  .grip.s,
  .grip.se,
  .grip.sw {
    bottom: -3px;
  }
  .grip.e,
  .grip.ne,
  .grip.se {
    right: -3px;
  }
  .grip.w,
  .grip.nw,
  .grip.sw {
    left: -3px;
  }
  .grip.ne,
  .grip.nw,
  .grip.se,
  .grip.sw {
    width: 24px;
    height: 24px;
  }
  .grip.nw,
  .grip.se {
    cursor: nwse-resize;
  }
  .grip.ne,
  .grip.sw {
    cursor: nesw-resize;
  }
  /* Görünen tutamak sağ alt köşede; diğer kenarlar imleçten anlaşılır. */
  .grip.se::after {
    content: '';
    position: absolute;
    right: 6px;
    bottom: 6px;
    width: 12px;
    height: 12px;
    border: solid var(--accent);
    border-width: 0 3px 3px 0;
    border-bottom-right-radius: 12px;
  }
  .x,
  .sizes,
  .now {
    position: absolute;
    background: var(--island);
    color: var(--text);
    box-shadow: 0 0 0 1px var(--line-strong);
  }
  .x {
    top: 8px;
    right: 8px;
    width: 26px;
    height: 26px;
    padding: 0;
    border: 0;
    border-radius: 50%;
    display: grid;
    place-items: center;
    cursor: pointer;
  }
  .x.pin {
    right: auto;
    left: 8px;
  }
  .x.pin.on {
    background: var(--accent);
    color: var(--on-accent);
  }
  .sizes button:disabled {
    opacity: 0.35;
    cursor: default;
  }
  .x:hover {
    color: var(--red, #ff6b81);
  }
  .x.pin:not(.on):hover {
    color: var(--accent);
  }
  .x.pin.on:hover {
    color: var(--on-accent);
  }
  .x svg {
    width: 16px;
    height: 16px;
    fill: none;
    stroke: currentColor;
    stroke-width: 2;
    stroke-linecap: round;
  }
  .sizes {
    left: 50%;
    bottom: 10px;
    transform: translateX(-50%);
    display: flex;
    padding: 3px;
    gap: 2px;
    border-radius: 13px;
  }
  .sizes button {
    width: 26px;
    height: 20px;
    padding: 0;
    border: 0;
    border-radius: 10px;
    background: none;
    color: var(--text-2);
    font: 650 11px/1 'Segoe UI Variable Text', 'Segoe UI', sans-serif;
    cursor: pointer;
  }
  .sizes button:hover {
    color: var(--text);
  }
  .sizes button.on {
    background: var(--accent);
    color: var(--on-accent);
  }
  button:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 2px;
  }
  .now {
    left: 50%;
    bottom: 10px;
    transform: translateX(-50%);
    padding: 4px 10px;
    border-radius: 12px;
    font: 600 11.5px/1.3 'Segoe UI Variable Text', 'Segoe UI', sans-serif;
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
  }
</style>
