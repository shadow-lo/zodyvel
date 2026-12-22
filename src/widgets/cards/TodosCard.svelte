<script lang="ts">
  // Yapılacaklar widget'ı: sıradaki iş iri yazılır, ötekiler altında soluk durur. Kutuya dokununca biter, altta yazıp
  // Enter ile eklenir, × ile silinir. Veri `today_snapshot` / `today://changed` (Z6 todos.dat, DPAPI); yeni yoklama yok.
  import { flip } from 'svelte/animate';
  import type { Todo } from '../../lib/types';
  import Frame from '../Frame.svelte';
  import Hero from '../Hero.svelte';
  import { FILL_ROWS, todosWidget } from '../model';
  import { openTab, todayOp, typing, wd } from '../data.svelte';

  let draft = $state('');

  async function add(e: SubmitEvent) {
    e.preventDefault();
    const text = draft.trim();
    if (text && (await todayOp({ op: 'addTodo', text }))) draft = '';
  }

  const view = $derived(todosWidget(wd.todosOn ? (wd.today?.todos ?? []) : [], FILL_ROWS));
  const first = $derived(view.rows[0]?.done === false ? view.rows[0] : undefined);
  const rest = $derived(first ? view.rows.slice(1) : view.rows);
  const more = $derived(view.open - 1);
</script>

{#snippet check(todo: Todo)}
  <button type="button" class="box" class:on={todo.done} onclick={() => todayOp({ op: 'toggleTodo', id: todo.id })} aria-pressed={todo.done} aria-label="{todo.text}: {todo.done ? 'geri aç' : 'bitir'}" title={todo.done ? 'Geri aç' : 'Bitti say'}>
    <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M5 12.5l5 5L19 7" /></svg>
  </button>
{/snippet}

<Frame id="todos" bare>
  {#if !wd.todosOn}
    <Hero full plain title="Bugün modülü kapalı" text="Ayarlar › Modüller'den aç." />
  {:else if !wd.today}
    <Hero full plain title={wd.todayMissed ? 'İşler okunamadı' : 'Yükleniyor…'} />
  {:else}
    {#if first}
      <div class="first">
        {@render check(first)}
        <button type="button" class="say hit" onclick={() => openTab('todos')} title={first.text}>{first.text}</button>
      </div>
      <small class="count">{more ? `${more} iş daha var` : 'Son iş'}</small>
    {:else}
      <button type="button" class="none hit" onclick={() => openTab('todos')} title="Adada aç"><span class="say">{view.done ? 'Hepsi bitti' : 'Yapılacak bir şey yok'}</span><small class="count">Yeni iş için dokun</small></button>
    {/if}
    <div class="rows wide long">
      <ul>
        {#each rest as todo (todo.id)}
          <li class="row" class:done={todo.done} animate:flip={{ duration: wd.motion === 'full' ? 220 : 0 }}>
            {@render check(todo)}
            <span class="cut" title={todo.text}>{todo.text}</span>
            <button type="button" class="del" onclick={() => todayOp({ op: 'removeTodo', id: todo.id })} aria-label="Sil: {todo.text}" title="Sil">×</button>
          </li>
        {/each}
      </ul>
    </div>
    <form class="wide long" onsubmit={add}>
      <input type="text" maxlength="120" placeholder="Yeni iş yaz" aria-label="Yeni iş" bind:value={draft} {...typing} />
    </form>
  {/if}
</Frame>

<style>
  .box svg {
    width: 11px;
    height: 11px;
    fill: none;
    stroke: var(--w-on);
    stroke-width: 3.4;
    stroke-linecap: round;
    stroke-linejoin: round;
    opacity: 0;
  }
  .box.on {
    background: var(--w-main);
  }
  .box.on svg {
    opacity: 1;
  }
  /* Kutu küçük, dokunma alanı büyük. */
  .box {
    position: relative;
  }
  .box::after {
    content: '';
    position: absolute;
    inset: -8px;
  }
  .box:focus-visible {
    border-radius: 50%;
  }
  .first {
    display: flex;
    align-items: center;
    gap: 13px;
  }
  .first .say {
    display: -webkit-box;
    -webkit-line-clamp: 1;
    line-clamp: 1;
    -webkit-box-orient: vertical;
    overflow: hidden;
    overflow-wrap: break-word;
    min-width: 0;
  }
  .none {
    display: block;
  }
  .none .say {
    display: block;
  }
  .rows {
    --row: 30px;
  }
  .row {
    gap: 12px;
    color: var(--w-dim);
  }
  .done .cut {
    text-decoration: line-through;
  }
  input {
    border-radius: 17px;
    padding: 0 14px;
  }
  .del {
    flex: none;
    width: 24px;
    height: 24px;
    border-radius: 12px;
    text-align: center;
    opacity: 0;
  }
  li:hover .del,
  .del:focus-visible {
    opacity: 1;
  }
  /* Küçük: kutu üstte, iş altta. */
  @container w (max-width: 259px) and (max-height: 249px) {
    .first,
    .none {
      flex: 1 1 0;
      min-height: 0;
      flex-direction: column;
      align-items: flex-start;
      justify-content: space-between;
      gap: 8px;
    }
    .none {
      display: flex;
    }
    .first .say {
      font-size: 18px;
      -webkit-line-clamp: 3;
      line-clamp: 3;
    }
    .count {
      margin-top: -5px;
    }
    .none .count {
      margin: 0;
    }
  }
  @container w (max-width: 259px) and (max-height: 150px) {
    .first .say {
      font-size: 16px;
      -webkit-line-clamp: 2;
      line-clamp: 2;
    }
  }
  @container w (min-width: 260px) {
    .say {
      font-size: 23px;
    }
    .first + .count,
    .none .count {
      display: none;
    }
  }
  @container w (min-width: 260px) and (max-height: 150px) {
    form {
      display: none;
    }
  }
  @container w (min-height: 250px) {
    .say {
      font-size: 23px;
    }
    .first {
      align-items: flex-start;
    }
    .first .box {
      margin-top: 5px;
    }
    .first .say {
      -webkit-line-clamp: 3;
      line-clamp: 3;
    }
    .count {
      display: none;
    }
    .rows {
      margin-top: 6px;
    }
  }
  @container w (min-height: 250px) and (max-width: 259px) {
    .say {
      font-size: 20px;
    }
    .first {
      flex-direction: column;
      gap: 10px;
    }
    .first .box {
      margin-top: 0;
    }
  }
  @container w (min-height: 250px) and (min-width: 260px) {
    .rows {
      --row: 36px;
      font-size: 16px;
    }
    .say {
      font-size: 27px;
    }
    .first .box {
      margin-top: 8px;
    }
  }
</style>
