<script lang="ts">
  // Kısayol satırının uyarısı: birleşim başka uygulamada ya da basılan tuşlar uygun değil.
  import { data } from '../lib/store.svelte';
  import type { ShortcutAction } from '../lib/types';
  import type { Recorder } from './shortcuts.svelte';

  let { rec, id }: { rec: Recorder; id: ShortcutAction } = $props();
</script>

{#if rec.status[id] === 'conflict' && data.settings.shortcuts[id]}
  <span class="warn">Başka bir uygulama bu birleşimi kullanıyor; başka bir tane seç.</span>
{/if}
{#if rec.recording === id && rec.hint}<span class="warn">{rec.hint}</span>{/if}
