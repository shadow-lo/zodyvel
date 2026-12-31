<script lang="ts">
  // Bilgisayar görünümü: işlemci, ekran kartı ve bellek; kullanım halkada, sıcaklık altında ya da ortasında. Ölçüm yalnız
  // ray açıkken yapılır (Rust `widgets_system`). Halkaya tıklayınca adada Bilgisayar ayrıntısı açılır.
  import { onMount } from 'svelte';
  import { measure, openTab, watchBase, watchLoad, wd } from '../data-core.svelte';
  import type { DrawerView } from '../drawer-layout';
  import { SYSTEM_FACES, type RingView } from './kinds';
  import Rail from './Rail.svelte';
  import SystemIcon from './SystemIcon.svelte';
  import { SYSTEM_CELL, systemRows } from './system';

  let { done }: { done: (turn: number) => void } = $props();

  let rail: Rail;
  const rows = $derived(wd.rail ? systemRows(wd.rail, wd.load) : []);
  const middle = $derived(new Map(rows.map(r => [r.ring.id, r.middle])));

  onMount(() => watchBase());
  onMount(() => watchLoad());
  onMount(() => () => measure(false));

  export function open(view: DrawerView): void {
    measure(true);
    void rail.open(view);
  }
  export const close = () => rail.close();
  export function gone(): void {
    measure(false);
    rail.gone();
  }
  function closed(turn: number): void {
    measure(false);
    done(turn);
  }
</script>

{#snippet center(ring: RingView, small: boolean)}
  {@const text = small ? null : middle.get(ring.id)}
  {#if text}
    <span class="num" class:hot={ring.hot} class:two={text.unit}>{text.text}{#if text.unit}<small>{text.unit}</small>{/if}</span>
  {:else}
    <span class="icon"><SystemIcon id={ring.id} /></span>
  {/if}
{/snippet}

<Rail bind:this={rail} kind="system" {rows} cell={SYSTEM_CELL} {center} faces={SYSTEM_FACES} face={wd.rail?.systemFace ?? 'icon'} press={() => openTab('pc')} done={closed} />

<style>
  .num {
    font-size: 14px;
    font-weight: 600;
    letter-spacing: -0.02em;
    font-variant-numeric: tabular-nums;
  }
  .two {
    display: grid;
    justify-items: center;
    line-height: 15px;
  }
  /* Ray her temada siyahtır, simgesi beyaz. */
  .icon {
    display: grid;
    color: #fff;
  }
  .hot {
    color: var(--red);
  }
  small {
    margin-top: -1px;
    font-size: 9.5px;
    font-weight: 500;
    line-height: 10px;
    color: var(--text-2);
  }
</style>
