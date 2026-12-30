<script lang="ts">
  import { todayOp, wd } from '../../../widgets/data-core.svelte';
  import { todosWidget } from '../../../widgets/model';
  import { doneShare } from '../../tile-view';
  import TileIcon from '../../TileIcon.svelte';
  import Pix from '../Pix.svelte';
  import Ic from './Ic.svelte';
  import Num from './Num.svelte';

  let { cards }: { cards: boolean } = $props();
  /** Panelde en çok bu kadar iş; fazlası sayıyla söylenir. */
  const ROWS = 7;
  const todos = $derived(wd.today?.todos ?? []);
  const view = $derived(todosWidget(todos, ROWS));
  let draft = $state('');
  async function add(event: SubmitEvent) {
    event.preventDefault();
    const text = draft.trim();
    if (text && (await todayOp({ op: 'addTodo', text }))) draft = '';
  }
</script>

{#snippet list()}
  {#each view.rows as t (t.id)}
    <button type="button" class="li" class:done={t.done} aria-pressed={t.done} onclick={() => todayOp({ op: 'toggleTodo', id: t.id })}><span class="ck0">{#if t.done}<Ic name="ok" size={13} />{/if}</span><span class="tt">{t.text}</span></button>
  {/each}
  {#if view.more > 0}<div class="sub">+{view.more} iş daha</div>{/if}
{/snippet}
{#snippet form()}
  <form class="add" onsubmit={add}><input bind:value={draft} maxlength="120" placeholder="Yeni iş ekle" aria-label="Yeni iş ekle" /><button class="ib" aria-label="Ekle"><Ic name="plus" size={15} /></button></form>
{/snippet}

{#if cards}
  <div class="card">
    <div class="rowx">
      <span class="grow"><b>Yapılacaklar</b><small>{#if view.open}{view.open} iş kaldı, {view.done} bitti{:else if view.done}Hepsi bitti{:else}İş yok{/if}</small></span>
      <Pix name="todo" box={22}><TileIcon id="todos" size={22} /></Pix>
    </div>
    {#if todos.length}<div class="track gap10"><i style:--f={doneShare(todos)}></i></div>{/if}
  </div>
  {#if view.rows.length}<div class="card tight4">{@render list()}</div>{/if}
  <div class="end6">{@render form()}</div>
{:else}
  <div class="hero low">
    <div class="bgx pfill" style:--f={doneShare(todos)}></div>
    <div class="rowx"><Num text={String(view.open)} dot={8} big /><span class="grow"><b>{view.open ? 'iş kaldı' : view.done ? 'Hepsi bitti' : 'İş yok'}</b>{#if view.done}<small>{view.done} iş bitti</small>{/if}</span></div>
  </div>
  {#if view.rows.length}<div class="list">{@render list()}</div>{/if}
  <div class="end6 gap6">{@render form()}</div>
{/if}
