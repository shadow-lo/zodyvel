<script lang="ts">
  // Bir göstergenin halkası ve ortası. Değer değişince bulunduğu yerden döner; ufak oynamada (masaüstünde iki saniyede
  // bir ölçüm gelir) doğrudan yerine geçer. Çekmece açılırken halkayı baştan doldurur (`data-fill`, Drawer.svelte).
  import { untrack } from 'svelte';
  import { motionLevel, osReducedMotion } from '../../lib/motion';
  import type { ZodyMood } from '../../lib/types';
  import { wd } from '../data-core.svelte';
  import Face from '../Face.svelte';
  import type { Gauge } from '../gauges';
  import { isCodex, type AiState } from '../rail/ai';
  import { sweep } from '../rail/motion';
  import SystemIcon from '../rail/SystemIcon.svelte';
  import Ring from '../Ring.svelte';

  let { g }: { g: Gauge } = $props();
  const MOOD: Record<AiState, ZodyMood> = { idle: 'idle', working: 'working', waiting: 'attention' };
  /** Bundan küçük değişim oynatılmaz. */
  const STEP = 0.04;

  let el: HTMLElement;
  let drawn = 0;
  $effect(() => {
    const to = g.fill;
    untrack(() => {
      if (to !== null && to !== drawn) sweep(el, drawn, to, Math.abs(to - drawn) < STEP ? 'off' : motionLevel({ reduceMotion: false, motion: wd.motion }, osReducedMotion()));
      drawn = to ?? 0;
    });
  });
</script>

<span class="gauge-ring" class:hot={g.hot} bind:this={el} data-fill={g.fill ?? undefined}>
  <Ring empty={g.fill === null}>
    {#if g.ai}
      <span class="face"><Face who={isCodex(g.id) ? 'codex' : 'claude'} mood={MOOD[g.ai.state]} size={40} body={g.ai.tint} tint={g.id === 'claude2' ? g.ai.tint : undefined} /></span>
    {:else if g.middle}
      <b>{g.middle.text}{#if g.middle.unit}<small>{g.middle.unit}</small>{/if}</b>
    {:else}
      <span class="icon"><SystemIcon id={g.id} /></span>
    {/if}
  </Ring>
</span>

<style>
  .gauge-ring {
    flex: none;
    --b: calc(var(--d) * var(--thick, 0.08));
    display: block;
  }
  .face,
  .icon {
    display: grid;
  }
  /* Ortadakiler halkayla birlikte büyür; çapı kartın boyu belirler. */
  .face > :global(*) {
    --s: calc(var(--d) * 0.62) !important;
  }
  .icon > :global(svg) {
    width: calc(var(--d) * var(--icon, 0.46));
    height: calc(var(--d) * var(--icon, 0.46));
  }
  b {
    display: grid;
    justify-items: center;
    font-size: calc(var(--d) * 0.31);
    font-weight: 600;
    line-height: 1.05;
    letter-spacing: -0.02em;
  }
  b small {
    font-size: calc(var(--d) * 0.19);
    font-weight: 500;
    line-height: 1;
  }
  .hot b {
    color: var(--red);
  }
</style>
