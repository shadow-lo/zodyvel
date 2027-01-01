<script lang="ts">
  // Çember menü: anahtar, kısayol, halkanın düzenleyicisi ve tema. Menü kapalıyken düzenleyici de çizilmez, listesi
  // okunmaz.
  import { data } from '../../lib/store.svelte';
  import Editor from '../cember/Editor.svelte';
  import Themes from '../cember/Themes.svelte';
  import Combo from '../Combo.svelte';
  import ComboNote from '../ComboNote.svelte';
  import { Recorder } from '../shortcuts.svelte';
  import { update } from '../state.svelte';
  import Group from '../ui/Group.svelte';
  import Row from '../ui/Row.svelte';

  const rec = new Recorder();
  const on = $derived(data.settings.features.ringMenu);
</script>

<svelte:window onkeydown={rec.onkeydown} onblur={rec.stop} />

<Group>
  <Row id="cember.cember-menuyu-kullan" checked={on} onchange={v => update(s => (s.features.ringMenu = v))} />
  {#if on}
    <Row id="cember.acan-kisayol">
      {#snippet below()}<ComboNote {rec} id="ring" />{/snippet}
      <Combo {rec} id="ring" title="Çember menü" />
    </Row>
  {/if}
</Group>

{#if on}
  <Group>
    <Row id="cember.icindekiler" />
    <div class="sub flush"><Editor /></div>
  </Group>
  <Group>
    <Row id="cember.tema" />
    <div class="sub flush"><Themes /></div>
  </Group>
{/if}

<style>
  /* Düzenleyicinin ve tema kartlarının kendi boşluğu var; sahne sayfanın tam genişliğini kullanır. */
  .sub.flush {
    padding: 0;
  }
</style>
