<script lang="ts">
  // Kısayollar: birleşime tıkla → yeni tuşlara bas (Esc: vazgeç). Satırlar ve kaydedici shortcuts.svelte.ts'te.
  import { defaultSettings } from '../../lib/types';
  import Combo from '../Combo.svelte';
  import ComboNote from '../ComboNote.svelte';
  import Icon from '../Icon.svelte';
  import { Recorder, ROWS } from '../shortcuts.svelte';
  import { update } from '../state.svelte';

  const rec = new Recorder();
</script>

<svelte:window onkeydown={rec.onkeydown} onblur={rec.stop} />

<header class="page-head">
  <h1>Kısayollar</h1>
  <p>Değiştirmek için birleşime tıkla, sonra yeni tuşlara bas (Esc: vazgeç). Ctrl, Alt veya Win gerekir.</p>
</header>

<section class="group">
  {#each ROWS as r (r.id)}
    <div class="row">
      <span class="ic"><Icon name={r.icon} /></span>
      <span class="tx"><b>{r.title}</b><small>{r.text}</small><ComboNote {rec} id={r.id} /></span>
      <Combo {rec} id={r.id} title={r.title} />
    </div>
  {/each}
</section>
<button class="link" onclick={() => update(s => (s.shortcuts = { ...defaultSettings.shortcuts }))}>Varsayılanlara dön</button>
