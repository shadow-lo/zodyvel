<script module lang="ts">
  type Drawing = typeof import('../mascot/Character.svelte').default;
  /** Karakterlerin çizimi; ayar açıkken ilk yüz çizilince bir kez iner. */
  let drawing = $state.raw<Drawing | null>(null);
</script>

<script lang="ts">
  // Widget pencerelerinde bir AI'ın yüzü: "Tatlı Zody'ler" açıksa kendi karakteri, kapalıysa bugünkü Zody. Karakterlerin
  // kodu yalnız ayar açıkken iner; inene kadar Zody durur. Burada durağandır.
  import type { ZodyMood } from '../lib/types';
  import type { CharacterId } from '../mascot/characters';
  import Zody from '../mascot/Zody.svelte';
  import { wd } from './data-core.svelte';

  let { who, mood, size, body, tint }: { who: CharacterId; mood: ZodyMood; size: number; body?: string; /** Karakterin gövde rengi; verilmezse kendi rengi. */ tint?: string } = $props();
  const Character = $derived(wd.cute ? drawing : null);

  $effect(() => {
    if (wd.cute && !drawing) void import('../mascot/Character.svelte').then(m => (drawing = m.default));
  });
</script>

{#if Character}<Character id={who} {mood} {size} {tint} />{:else}<Zody {mood} {size} {body} />{/if}
