<script lang="ts">
  // Sade › Sabitler: ilk beş kısayol. Ekleme ve sıralama Ayarlar ve Sekmeler'de.
  import './sade.css';
  import { appHue, appIcon, appLetter, launchApp } from '../../../lib/apps.svelte';
  import { data } from '../../../lib/store.svelte';
  import type { AppShortcut } from '../../../lib/types';
  import type { IslandShell } from '../../shell/shell.svelte';
  import SadeEmpty from './SadeEmpty.svelte';

  let { s }: { s: IslandShell } = $props();
  const apps = $derived((data.settings.apps ?? []).slice(0, 5));
  let error = $state<string | null>(null);
  async function open(app: AppShortcut) {
    error = await launchApp(app);
    if (!error) s.send({ type: 'outside' });
  }
</script>

<div class="sd">
  {#if apps.length}
    <div class="cells">
      {#each apps as a (a.id)}
        {@const icon = appIcon(a)}
        <button class="cell" title={a.name} onclick={() => open(a)}>
          <span class="ic" style:--h={appHue(a)} class:letter={!icon}>{#if icon}<img src={icon} alt="" />{:else}{appLetter(a)}{/if}</span><span class="cut">{a.name}</span>
        </button>
      {/each}
    </div>
    {#if error}<p class="none err cut">{error}</p>{/if}
  {:else}
    <SadeEmpty title="Sabitlenmiş uygulama yok." />
  {/if}
</div>

<style>
  .cell {
    width: 76px;
    height: 98px;
    padding: 0 4px;
  }
  .ic {
    width: 48px;
    height: 48px;
    border-radius: 15px;
    display: grid;
    place-items: center;
    background: var(--surface-2);
    color: var(--text);
    font-size: 19px;
    font-weight: 600;
  }
  .letter {
    background: hsl(var(--h) 45% 32%);
  }
  .ic img {
    width: 30px;
    height: 30px;
  }
</style>
