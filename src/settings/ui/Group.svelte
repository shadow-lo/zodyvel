<script lang="ts">
  // Satır kümesi: isteğe bağlı küçük başlık ve kart.
  import type { Snippet } from 'svelte';

  let { title = '', children }: { title?: string; children: Snippet } = $props();
</script>

{#if title}<h2 class="group-h">{title}</h2>{/if}
<section class="group">{@render children()}</section>
