<script lang="ts">
  // Sade › Raf: en yeni dört dosya; tutup sürükleyince Windows sürüklemesi başlar (dosya kopyalanır).
  import './sade.css';
  import { paperOf } from '../../../lib/sade';
  import { pastThreshold } from '../../../lib/shelf';
  import { shelfDragOut, type IslandContext } from '../../../lib/store.svelte';
  import type { ShelfItem } from '../../../lib/types';
  import type { IslandShell } from '../../shell/shell.svelte';
  import SadeEmpty from './SadeEmpty.svelte';

  let { s, ctx }: { s: IslandShell; ctx: IslandContext } = $props();
  const files = $derived(ctx.shelf.slice(0, 4));
  let press: { x: number; y: number; item: ShelfItem } | null = null;
  function onpointermove(e: PointerEvent) {
    if (!press || !(e.buttons & 1)) return void (press = null);
    if (!pastThreshold(e.clientX - press.x, e.clientY - press.y)) return;
    const { item } = press;
    press = null;
    void shelfDragOut([item]).finally(s.cursor.shelfOutDone);
  }
</script>

<svelte:window onpointerup={() => (press = null)} />

<div class="sd">
  {#if files.length}
    <div class="cells">
      {#each files as f (f.id)}
        {@const paper = paperOf(f)}
        <div class="cell" role="img" aria-label={f.name} title={f.name} onpointerdown={e => e.button === 0 && (press = { x: e.clientX, y: e.clientY, item: f })} {onpointermove}>
          <span class="paper" class:dir={f.dir} style:--k={paper.color}>{paper.ext}</span><span class="cut">{f.name}</span>
        </div>
      {/each}
    </div>
    <p class="none hint">Tutup istediğin yere sürükle</p>
  {:else}
    <SadeEmpty title="Raf boş" note="Dosyayı adaya sürükle" />
  {/if}
</div>

<style>
  .cells {
    gap: 6px;
  }
  .cell {
    width: 90px;
    height: 96px;
    padding: 0 6px;
    cursor: grab;
    touch-action: none;
  }
  .paper {
    width: 42px;
    height: 50px;
    box-sizing: border-box;
    padding-bottom: 7px;
    border-radius: 5px 13px 7px 7px;
    display: grid;
    place-items: end center;
    background: color-mix(in srgb, var(--k) 34%, #14161d);
    color: var(--text);
    font-size: 10.5px;
    font-weight: 700;
  }
  .dir {
    position: relative;
    width: 50px;
    height: 40px;
    margin: 5px 0;
    border-radius: 3px 9px 9px;
  }
  .dir::before {
    content: '';
    position: absolute;
    left: 0;
    bottom: 100%;
    width: 21px;
    height: 5px;
    border-radius: 5px 5px 0 0;
    background: inherit;
  }
  .hint {
    margin-top: 10px;
    font-size: 12.5px;
  }
</style>
