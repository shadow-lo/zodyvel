<script lang="ts">
  // Çember menü: anahtar, kısayol, halkanın düzenleyicisi ve tema (design/cember-menu/cember-ayar.html, düzen A). Menü
  // kapalıyken düzenleyici de çizilmez, listesi okunmaz.
  import { data } from '../../lib/store.svelte';
  import Editor from '../cember/Editor.svelte';
  import Themes from '../cember/Themes.svelte';
  import Combo from '../Combo.svelte';
  import ComboNote from '../ComboNote.svelte';
  import Icon from '../Icon.svelte';
  import { Recorder } from '../shortcuts.svelte';
  import { update } from '../state.svelte';

  const rec = new Recorder();
  const on = $derived(data.settings.features.ringMenu);
</script>

<svelte:window onkeydown={rec.onkeydown} onblur={rec.stop} />

<header class="page-head">
  <h1>Çember menü</h1>
  <p>İmlecin olduğu yerde açılan yuvarlak menü: uygulamaların, dosyaların ve Zodyvel tek harekette.</p>
</header>

<section class="group">
  <label class="row">
    <span class="ic"><Icon name="ring" /></span>
    <span class="tx">
      <b>Çember menü</b>
      <small>Kapalıyken penceresi ve kısayolu yoktur, bellek tutmaz.</small>
    </span>
    <input class="switch" type="checkbox" role="switch" checked={on} onchange={e => update(s => (s.features.ringMenu = e.currentTarget.checked))} />
  </label>
  {#if on}
    <div class="row">
      <span class="ic"><Icon name="key" /></span>
      <span class="tx">
        <b>Menüyü açan kısayol</b>
        <small>Kısa bas: menü açık kalır. Basılı tut, öğeye git, bırak: açılır.</small>
        <ComboNote {rec} id="ring" />
      </span>
      <Combo {rec} id="ring" title="Çember menü" />
    </div>
  {/if}
</section>

{#if on}
  <section class="group"><Editor /></section>
  <section class="group">
    <h3>Çember menünün teması</h3>
    <Themes />
  </section>
{/if}
