<script lang="ts">
  // Bir kısayolun düğmeleri: tıkla, yeni tuşlara bas. Satırın kendisini sayfa çizer, uyarılar `warn` ile onun içindedir.
  import { data } from '../lib/store.svelte';
  import type { ShortcutAction } from '../lib/types';
  import type { Recorder } from './shortcuts.svelte';
  import { update } from './state.svelte';

  let { rec, id, title }: { rec: Recorder; id: ShortcutAction; title: string } = $props();
  const combo = $derived(data.settings.shortcuts[id]);
  const recording = $derived(rec.recording === id);
</script>

<button class="combo mono" class:recording class:empty={!combo} onclick={() => rec.toggle(id)}>{recording ? 'Tuşlara bas…' : combo || 'Yok'}</button>
<button class="clear" aria-label="{title} kısayolunu kaldır" title="Kaldır" disabled={!combo} onclick={() => update(s => (s.shortcuts[id] = ''))}>×</button>

<style>
  .combo {
    min-width: 150px;
    height: 30px;
    padding: 0 12px;
    border-radius: 9px;
    background: var(--surface-2);
    border: 1px solid var(--line-strong);
    font-weight: 600;
    font-size: var(--fs-12);
    flex: none;
  }
  .combo:hover {
    background: var(--surface-3);
  }
  .combo.empty {
    color: var(--text-3);
    font-weight: 400;
  }
  .combo.recording {
    background: transparent;
    color: var(--accent-soft);
    border-color: var(--accent);
  }
  .clear {
    width: 26px;
    height: 26px;
    border-radius: 8px;
    color: var(--text-3);
    font-size: var(--fs-16);
    flex: none;
  }
  .clear:hover:not(:disabled) {
    background: var(--surface-2);
    color: var(--text);
  }
  .clear:disabled {
    visibility: hidden;
  }
</style>
