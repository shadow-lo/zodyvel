<script lang="ts">
  // Zody: ekran çerçeveli iki göz (Sade B). Çerçeve hep nötr; gözün rengi yalnız durumu söyler (ajan rengi yok).
  // Hiçbir animasyon yok (boşta CPU kuralı).
  import type { Tone } from './lib/view';
  let { size = 'md', tone = 'idle' }: { size?: 'sm' | 'md' | 'lg' | 'big'; tone?: Tone } = $props();
</script>

<div class="zody {size === 'md' ? '' : size} st-{tone}" aria-hidden="true"><i></i><i></i></div>
