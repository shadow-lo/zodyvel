<script lang="ts">
  // Mail: adada göster anahtarı ve Gmail hesapları (sources/MailSetup).
  import { onMount } from 'svelte';
  import { isOn, setOn } from '../../lib/modules';
  import { hub, sourceState, watchSources } from '../../lib/sources.svelte';
  import { data } from '../../lib/store.svelte';
  import { go, update } from '../state.svelte';
  import Group from '../ui/Group.svelte';
  import Row from '../ui/Row.svelte';
  import MailSetup from './sources/MailSetup.svelte';

  onMount(() => watchSources());
  const on = $derived(isOn(data.settings, 'mail'));
</script>

<Group>
  <Row id="mail.maili-adada-goster" checked={on} onchange={v => update(s => setOn(s, 'mail', v))}>
    {#snippet below()}
      {#if on && data.settings.appearance.look !== 'new'}
        <span class="warn">Yalnız Yeni görünümde. <button type="button" class="link" onclick={() => go('gorunum')}>Görünüm</button></span>
      {/if}
      {#if on && hub.paused}<span class="warn">Duraklatıldı (tepsi)</span>{/if}
    {/snippet}
  </Row>
  <MailSetup state={sourceState('mail')} />
</Group>
