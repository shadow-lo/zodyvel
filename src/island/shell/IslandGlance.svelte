<script lang="ts">
  // G5 diğer oturum göz atması (DERIN 4.4; eskiden Island.svelte'de): ada açıkken başka bir oturum bitince/hata
  // verince 2 sn adı ve rengi görünür. Tıklayınca o oturum açılır.
  import { fade } from 'svelte/transition';
  import type { IslandShell } from './shell.svelte';

  let { s }: { s: IslandShell } = $props();
</script>

{#if s.notices.glance && s.island.level > 0}
  {@const g = s.notices.glance}
  <button class="glance once" style:--gc="var(--ag-{g.tool}, var(--ag-other))" onclick={() => s.router.openGlance(g)} transition:fade={{ duration: s.reduce ? 0 : 160 }} title="Bu oturumu aç">
    <i class="gd" class:err={g.kind === 'error'}></i><b>{g.project}</b>{g.kind === 'error' ? 'hata verdi' : 'bitti'}
  </button>
{/if}

<style>
  .glance {
    position: absolute;
    z-index: 3;
    left: calc((100% + var(--il) - var(--ir)) / 2);
    bottom: calc(var(--ib) + 10px);
    display: flex;
    align-items: center;
    gap: 7px;
    max-width: 360px;
    padding: 5px 12px 5px 9px;
    border-radius: 999px;
    border: 1px solid color-mix(in srgb, var(--gc), transparent 55%);
    background: var(--pop-bg);
    box-shadow: var(--pop-shadow);
    font-size: var(--fs-12);
    color: var(--text-2);
    white-space: nowrap;
    translate: -50% 0;
    animation: glance-in var(--t-base) var(--spring) both;
  }
  .glance b {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    color: var(--text);
    font-weight: 600;
  }
  .gd {
    flex: none;
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: var(--gc);
    box-shadow: 0 0 0 2px color-mix(in srgb, var(--st-done), transparent 40%);
  }
  .gd.err {
    box-shadow: 0 0 0 2px color-mix(in srgb, var(--st-error), transparent 40%);
  }
  @keyframes glance-in {
    from {
      opacity: 0;
      transform: translateY(6px);
    }
  }
</style>
