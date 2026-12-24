<script lang="ts">
  // Yapılacaklar: açık işler, tıklayınca işaretlenir. Bu açılışta işaretlenen iş yerinde kalır, yanlış tıklama geri alınabilsin.
  import StartIcon from './StartIcon.svelte';
  import { markTodo, sd } from './data.svelte';

  let { large }: { large: boolean } = $props();
  let marked = $state<number[]>([]);
  const all = $derived(sd.today?.todos ?? []);
  const left = $derived(all.filter(t => !t.done).length);
  const rows = $derived(all.filter(t => !t.done || marked.includes(t.id)).slice(0, large ? 4 : 2));

  function mark(id: number) {
    if (!marked.includes(id)) marked.push(id);
    void markTodo(id);
  }
</script>

{#if large && rows.length}<h3>{left ? `${left} iş kaldı` : 'Hepsi bitti'}</h3>{/if}
{#if rows.length}
  <div class="list" class:large>
    {#each rows as t (t.id)}
      <button class:done={t.done} data-nav role="checkbox" aria-checked={t.done} title={t.text} onclick={() => mark(t.id)}>
        <i>{#if t.done}<StartIcon name="check" size={13} />{/if}</i><span class="s-cut">{t.text}</span>
      </button>
    {/each}
  </div>
{:else}
  <p>{sd.today ? 'Yapılacak iş yok' : ''}</p>
{/if}

<style>
  h3 {
    margin: 0 0 9px;
    font-size: 15px;
    font-weight: 620;
    line-height: 1.3;
  }
  .list {
    margin: auto -8px;
    display: grid;
    gap: 1px;
  }
  .list.large {
    margin-top: 0;
  }
  button {
    width: 100%;
    min-width: 0;
    height: 31px;
    padding: 0 8px;
    border-radius: 9px;
    display: flex;
    align-items: center;
    gap: 10px;
    text-align: left;
    color: var(--text);
    font-size: 13px;
  }
  button:hover {
    background: var(--surface-2);
  }
  i {
    flex: none;
    width: 17px;
    height: 17px;
    border-radius: 6px;
    display: grid;
    place-items: center;
    box-shadow: inset 0 0 0 1.6px var(--text-3);
  }
  .done i {
    background: var(--st-done);
    box-shadow: none;
    color: #14161d;
  }
  .done span {
    color: var(--text-3);
    text-decoration: line-through;
  }
  p {
    margin: auto 0;
    color: var(--text-2);
    font-size: 13px;
  }
</style>
