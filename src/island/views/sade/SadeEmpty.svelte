<script lang="ts">
  // Sade: boş ekran. Zody, kısa başlık ve varsa tek cümle.
  import type { ZodyMood } from '../../../lib/types';
  import type { CharacterId } from '../../../mascot/characters';
  import Crew from '../../../mascot/Crew.svelte';

  let { title, note, mood = 'idle', who = 'zody' }: { title: string; note?: string; mood?: ZodyMood; who?: CharacterId } = $props();
</script>

<div class="empty">
  <Crew {who} {mood} size={64} />
  <span class="tx"><b>{title}</b>{#if note}<span>{note}</span>{/if}</span>
</div>
