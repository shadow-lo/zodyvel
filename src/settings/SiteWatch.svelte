<script lang="ts">
  // Site izleme adresleri (Faz 5 F3; Bilgisayar › Site izle açıkken görünür). En çok 5 adres. Son bakış
  // sonucu ("son: 200 · 142 ms") sayfa açılınca bir kez sorulur; burada yoklama yok.
  import { onMount } from 'svelte';
  import { call, inTauri } from '../lib/ipc';
  import { addUrl, MAX_SITES, statusText, type SiteStatus } from '../lib/sites';
  import { data } from '../lib/store.svelte';
  import { update } from './state.svelte';

  const urls = $derived(data.settings.sites?.urls ?? []);
  let input = $state('');
  let error = $state<string | null>(null);
  let status = $state<SiteStatus[]>([]);

  onMount(() => {
    if (inTauri) void call<SiteStatus[]>('sites_status').then(s => (status = s ?? []));
  });

  function add(event: SubmitEvent) {
    event.preventDefault();
    const next = addUrl(urls, input);
    if ('error' in next) return void (error = next.error);
    error = null;
    input = '';
    update(s => (s.sites = { urls: next.urls }));
  }

  function remove(url: string) {
    error = null;
    update(s => (s.sites = { urls: urls.filter(u => u !== url) }));
  }
</script>

<div class="sites">
  {#each urls as url (url)}
    {@const s = status.find(x => x.url === url)}
    <div class="site">
      <span class="dot" class:up={s?.up === true} class:down={s?.up === false} aria-hidden="true"></span>
      <span class="tx"><b class="mono">{url}</b><small>{statusText(s)}</small></span>
      <button class="btn" onclick={() => remove(url)}>Kaldır</button>
    </div>
  {/each}
  {#if urls.length < MAX_SITES}
    <form class="site add" onsubmit={add}>
      <input type="text" placeholder="https://ornek.com" bind:value={input} aria-label="İzlenecek site adresi" />
      <button class="btn" type="submit" disabled={!input.trim()}>+ Adres ekle</button>
    </form>
  {/if}
  {#if error}<p class="err" role="status">{error}</p>{/if}
</div>

<style>
  .sites {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .site {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px 10px;
  }
  .dot {
    flex: none;
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: var(--text-3);
  }
  .dot.up {
    background: var(--st-done, var(--green));
  }
  .dot.down {
    background: var(--st-error, #ff6b6b);
  }
  .tx {
    flex: 1 1 180px;
    min-width: 0;
    display: flex;
    flex-direction: column;
  }
  .tx b {
    font-weight: 500;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .tx small {
    color: var(--text-3);
    font-size: var(--fs-11);
  }
  .add input {
    flex: 1 1 180px;
    min-width: 0;
    padding: 7px 10px;
    border-radius: 8px;
    border: 1px solid var(--line);
    background: var(--surface-2);
    color: var(--text);
    font: inherit;
  }
  .err {
    margin: 0;
    color: var(--st-error, #ff6b6b);
    font-size: var(--fs-11);
  }
</style>
