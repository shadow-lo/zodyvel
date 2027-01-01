<script lang="ts">
  // GitHub: adada göster anahtarı, hesap (sources/GithubSetup) ve bilgisayardaki depolar (sources/LocalGitSetup).
  import { onMount } from 'svelte';
  import { isOn, setOn } from '../../lib/modules';
  import { hub, sourceState, watchSources } from '../../lib/sources.svelte';
  import { data } from '../../lib/store.svelte';
  import { go, update } from '../state.svelte';
  import Group from '../ui/Group.svelte';
  import More from '../ui/More.svelte';
  import Row from '../ui/Row.svelte';
  import GithubSetup from './sources/GithubSetup.svelte';
  import LocalGitSetup from './sources/LocalGitSetup.svelte';

  onMount(() => watchSources());
  const on = $derived(isOn(data.settings, 'github'));
  const sources = $derived(data.settings.features.sources);
  const classic = $derived(data.settings.appearance.look !== 'new');
</script>

{#snippet newLook()}
  <span class="warn">Yalnız Yeni görünümde. <button type="button" class="link" onclick={() => go('gorunum')}>Görünüm</button></span>
{/snippet}

<Group>
  <Row id="github.githubi-adada-goster" checked={on} onchange={v => update(s => setOn(s, 'github', v))}>
    {#snippet below()}
      {#if on && classic}{@render newLook()}{/if}
      {#if on && hub.paused}<span class="warn">Duraklatıldı (tepsi)</span>{/if}
    {/snippet}
  </Row>
  <Row id="github.github-hesabi" />
  <div class="sub"><GithubSetup state={sourceState('github')} /></div>
</Group>

<Group>
  <LocalGitSetup />
</Group>

<More page="github">
  <Row id="github.hepsini-tek-sekmede-topla" checked={sources} onchange={v => update(s => (s.features.sources = v))}>
    {#snippet below()}
      {#if sources && classic}{@render newLook()}{/if}
    {/snippet}
  </Row>
</More>
