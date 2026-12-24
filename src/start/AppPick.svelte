<script lang="ts">
  // Projeye uygulama seçme: arama kutusu listeyi süzer, tıklama işaretler. "Bitti", Esc ya da çıkmak kaydeder.
  import AppIcon from './AppIcon.svelte';
  import { sd } from './data.svelte';
  import { pickRows } from './model';
  import StartIcon from './StartIcon.svelte';

  interface Props {
    look: 'island' | 'band';
    query: string;
    /** Açılıştaki seçim: bunlar başta durur, işaretledikçe sıra oynamaz. */
    first: readonly string[];
    ids: readonly string[];
    ontoggle: (id: string) => void;
  }
  let { look, query, first, ids, ontoggle }: Props = $props();
  const rows = $derived(sd.apps ? pickRows(sd.apps, first, query) : null);
</script>

{#if rows?.length}
  <div class="s-card list {look}" role="group" aria-label="Uygulamalar">
    {#each rows as app (app.id)}
      {@const on = ids.includes(app.id)}
      <button class="app" class:on data-nav role="checkbox" aria-checked={on} title={app.note ? `${app.name}, ${app.note}` : app.name} onclick={() => ontoggle(app.id)}>
        <AppIcon id={app.id} name={app.name} size={28} lazy /><span class="s-cut">{app.name}{#if app.note}<small>{app.note}</small>{/if}</span>
        <i>{#if on}<StartIcon name="check" size={14} />{/if}</i>
      </button>
    {/each}
  </div>
{:else}
  <div class="say">{#if rows}<p>{sd.apps?.length ? 'Bu adla uygulama yok.' : 'Uygulama listesi okunamadı.'}</p>{/if}</div>
{/if}

<style>
  .list {
    flex: 1;
    padding: 8px;
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    grid-auto-rows: 44px;
    gap: 2px;
    overflow: hidden auto;
  }
  .band {
    grid-template-columns: repeat(4, minmax(0, 1fr));
  }
  .app {
    min-width: 0;
    padding: 0 12px;
    border-radius: 12px;
    display: flex;
    align-items: center;
    gap: 12px;
    text-align: left;
    font-size: 13.5px;
    color: var(--text);
  }
  .app > span {
    min-width: 0;
  }
  .app:hover,
  .app:focus-visible,
  .on {
    background: var(--surface-2);
  }
  small {
    margin-left: 7px;
    color: var(--text-3);
    font-size: 11.5px;
  }
  i {
    flex: none;
    width: 20px;
    height: 20px;
    margin-left: auto;
    border-radius: 7px;
    display: grid;
    place-items: center;
    box-shadow: inset 0 0 0 1.5px var(--wa-20);
  }
  .on i {
    background: var(--text);
    color: var(--on-bright);
    box-shadow: none;
  }
  .say {
    flex: 1;
    display: grid;
    place-items: center;
    color: var(--text-2);
    font-size: 14px;
  }
  @media (max-width: 720px) {
    .list {
      grid-template-columns: repeat(2, minmax(0, 1fr));
    }
  }
</style>
