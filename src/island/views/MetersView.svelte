<script lang="ts">
  // Gün › Zodymetre (sade B, Faz 3): Zodymetreler Bugün ekranından buraya taşındı (30.11.2026).
  // Bileşen aynı (Meters); süreyi Rust tutar, saniyelik sayaç yalnız biri çalışırken ve ekran açıkken.
  import type { IslandContext } from '../../lib/store.svelte';
  import Meters from '../parts/Meters.svelte';

  let { ctx }: { ctx: IslandContext } = $props();
</script>

<div class="body"><Meters meters={ctx.meters} big /></div>

<style>
  .body {
    height: calc(100% - var(--bar-h, 36px));
    padding: 4px 14px 14px;
    display: flex;
    flex-direction: column;
  }
  .body > :global(*) {
    flex: 1;
    min-height: 0;
  }
</style>
