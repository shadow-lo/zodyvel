<script lang="ts">
  // Kısayollar: birleşime tıkla, yeni tuşlara bas (Esc: vazgeç). Kaydedici shortcuts.svelte.ts'te.
  import { noAi } from '../../lib/modules';
  import { data } from '../../lib/store.svelte';
  import { defaultSettings } from '../../lib/types';
  import Combo from '../Combo.svelte';
  import ComboNote from '../ComboNote.svelte';
  import { KEYS } from '../rows/genel';
  import { Recorder, ROWS } from '../shortcuts.svelte';
  import { update } from '../state.svelte';
  import Group from '../ui/Group.svelte';
  import Row from '../ui/Row.svelte';

  const rec = new Recorder();
  const everyday = KEYS.filter(k => !k[2]);
  const ai = KEYS.filter(k => k[2]);
  const helpOf = (id: string) => ROWS.find(r => r.id === id)?.text;
</script>

<svelte:window onkeydown={rec.onkeydown} onblur={rec.stop} />

{#snippet keys(list: typeof KEYS)}
  {#each list as [id, title] (id)}
    <Row id="kisayol.{id}" help={helpOf(id)}>
      <Combo {rec} {id} {title} />
      {#snippet below()}<ComboNote {rec} {id} />{/snippet}
    </Row>
  {/each}
{/snippet}

<Group>{@render keys(everyday)}</Group>
{#if !noAi(data.settings)}
  <Group title="Yapay zekâ">{@render keys(ai)}</Group>
{/if}
<Group>
  <Row id="kisayol.varsayilanlara-don">
    <button class="btn" onclick={() => update(s => (s.shortcuts = { ...defaultSettings.shortcuts }))}>Varsayılanlara dön</button>
  </Row>
</Group>
