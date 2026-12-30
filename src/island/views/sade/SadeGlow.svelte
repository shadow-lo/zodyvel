<script lang="ts">
  // Sade: ekranın köşesinde konusunun renginde hareketsiz ışık. Ada zemininin üstünde, içeriğin altında; tıklama
  // almaz. Renk değişince eskisi sönüp yenisi belirir (yalnız opacity).
  import { fade } from 'svelte/transition';
  import type { Glow } from '../../../lib/sade';
  import { COMPACT } from '../../levels';

  let { glow, dim, dock, reduce }: { glow: Glow; dim: boolean; dock: boolean; reduce: boolean } = $props();
</script>

{#key `${glow.am}|${glow.am2}`}
  <div class="glow" class:dim class:dock style:width="{COMPACT.w}px" style:height="{COMPACT.h}px" style:--am={glow.am} style:--am2={glow.am2} transition:fade|global={{ duration: reduce ? 0 : 220 }}></div>
{/key}

<style>
  .glow {
    position: absolute;
    top: 0;
    left: 50%;
    transform: translateX(-50%);
    pointer-events: none;
    opacity: 0.2;
    background:
      radial-gradient(75% 95% at 12% 105%, var(--am), transparent 72%),
      radial-gradient(45% 70% at 100% 0, var(--am2), transparent 75%);
  }
  /* Camın arkası açık renkli. */
  .dim {
    opacity: 0.1;
  }
  .dock {
    top: auto;
    bottom: 0;
    left: 0;
    transform: none;
  }
</style>
