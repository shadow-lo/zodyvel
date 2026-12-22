<script lang="ts">
  // Isıtma çizimi için bağlam sağlayıcı: içindeki ekranlar `isWarm()` ile IPC'yi atlar.
  import type { Snippet } from 'svelte';
  import { markWarm } from '../../lib/warm';

  let { children }: { children: Snippet } = $props();
  markWarm();
</script>

{@render children()}
