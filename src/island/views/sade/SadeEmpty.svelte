<script lang="ts">
  // Sade: boş ekran. Zody, kısa başlık ve varsa tek cümle.
  import type { ZodyMood } from '../../../lib/types';
  import Zody from '../../../mascot/Zody.svelte';

  let { title, note, mood = 'idle' }: { title: string; note?: string; mood?: ZodyMood } = $props();
</script>

<div class="empty">
  <Zody {mood} size={64} />
  <span class="tx"><b>{title}</b>{#if note}<span>{note}</span>{/if}</span>
</div>
