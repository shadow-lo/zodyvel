<script lang="ts">
  // Yapılacaklar sekmesi (Z6, S3 kararı): tek liste, proje etiketi (git deposu adı), etikete göre süzme.
  // Solda süzgeç (Hepsi · etiketler · Etiketsiz, açık iş sayısıyla), sağda liste ve yazma kutusu.
  // Yazarken "#etiket" işi o projeye koyar; etiket yoksa açık süzgeç kullanılır. Zody'ye "yapılacaklara …
  // ekle" demek de aynı listeye yazar (lib/commands.ts). Veri Rust'ta, diskte DPAPI ile şifreli.
  // Animasyon yok; tek değişen şey hover'da × düğmesinin görünmesi (opacity).
  import { startTyping, todayApply, type IslandContext } from '../../lib/store.svelte';
  import { ALL, openCount, splitTag, tagsOf, visibleTodos, type TodoFilter } from '../../lib/todos';

  let { ctx }: { ctx: IslandContext } = $props();

  const todos = $derived(ctx.today?.todos ?? []);
  // Öneri: AI oturumlarının proje/klasör adları (git deposu adıyla çoğunlukla aynı).
  const projects = $derived(ctx.agents.map(a => a.category ?? '').filter(Boolean));
  const listTags = $derived(tagsOf(todos));
  const allTags = $derived(tagsOf(todos, projects));
  const untagged = $derived(todos.some(t => !t.tag));

  let filter = $state<TodoFilter>(ALL);
  // Süzülen etiketin son işi silinince süzgeç "Hepsi"ne döner.
  $effect(() => {
    if (filter !== ALL && filter !== '' && !listTags.includes(filter)) filter = ALL;
    if (filter === '' && !untagged) filter = ALL;
  });
  const shown = $derived(visibleTodos(todos, filter));
  const doneHere = $derived(shown.some(t => t.done));

  let text = $state('');
  let error = $state<string | null>(null);
  let editing = $state<number | null>(null);

  async function add() {
    const { text: body, tag } = splitTag(text, filter === ALL ? '' : filter);
    if (!body) return;
    error = await todayApply({ op: 'addTodo', text: body, tag });
    if (!error) text = '';
  }
  function onkeydown(event: KeyboardEvent) {
    if (event.key === 'Enter') void add();
  }
  async function retag(id: number, tag: string) {
    editing = null;
    error = await todayApply({ op: 'tagTodo', id, tag });
  }
  async function clearDone() {
    error = await todayApply({ op: 'clearDone', tag: filter === ALL ? undefined : filter });
  }
</script>

<div class="body">
  <nav class="filters" aria-label="Projeye göre süz" data-scroll>
    <button class:on={filter === ALL} onclick={() => (filter = ALL)}>Hepsi<small>{openCount(todos, ALL) || ''}</small></button>
    {#each listTags as tag (tag)}
      <button class:on={filter === tag} onclick={() => (filter = tag)} title={tag}><span>#{tag}</span><small>{openCount(todos, tag) || ''}</small></button>
    {/each}
    {#if untagged && listTags.length}
      <button class:on={filter === ''} onclick={() => (filter = '')}>Etiketsiz<small>{openCount(todos, '') || ''}</small></button>
    {/if}
  </nav>

  <section class="list">
    <div class="add">
      <input
        bind:value={text}
        onfocus={startTyping}
        {onkeydown}
        placeholder={filter !== ALL && filter ? `#${filter} için yeni iş…` : 'Yeni iş… (#proje ile etiketle)'}
        maxlength="170"
      />
      <button onclick={add} disabled={!text.trim()} aria-label="Ekle">+</button>
    </div>

    <ul data-scroll>
      {#each shown as t (t.id)}
        <li class:ok={t.done}>
          <button class="item" onclick={() => todayApply({ op: 'toggleTodo', id: t.id })} aria-pressed={t.done}>
            <span class="cb">{t.done ? '✓' : ''}</span><span class="tx" title={t.text}>{t.text}</span>
          </button>
          {#if editing === t.id}
            <!-- svelte-ignore a11y_autofocus -->
            <select autofocus value={t.tag} onchange={e => retag(t.id, e.currentTarget.value)} onblur={() => (editing = null)} aria-label="Proje etiketi">
              <option value="">Etiketsiz</option>
              {#each allTags as tag (tag)}<option value={tag}>#{tag}</option>{/each}
            </select>
          {:else}
            <button class="tag" class:none={!t.tag} onclick={() => (editing = t.id)} title="Proje etiketini değiştir">{t.tag ? `#${t.tag}` : '#'}</button>
          {/if}
          <button class="x" aria-label="Sil" title="Sil" onclick={() => todayApply({ op: 'removeTodo', id: t.id })}>×</button>
        </li>
      {:else}
        <li class="empty">{todos.length ? 'Bu süzgeçte iş yok.' : "Liste boş. Buraya yaz ya da Zody'ye \"yapılacaklara … ekle\" de."}</li>
      {/each}
    </ul>

    <footer>
      {#if error}<p class="err">{error}</p>{:else}<p class="hint">{openCount(todos, filter)} açık iş</p>{/if}
      {#if doneHere}<button class="clear" onclick={clearDone}>Bitenleri temizle</button>{/if}
    </footer>
  </section>
</div>

<style>
  .body {
    height: calc(100% - var(--bar-h, 36px));
    padding: 4px 14px 14px;
    display: grid;
    grid-template-columns: 150px minmax(0, 1fr);
    gap: 10px;
    min-height: 0;
  }
  .filters {
    display: flex;
    flex-direction: column;
    gap: 3px;
    overflow: auto;
    min-height: 0;
  }
  .filters button {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 6px 9px;
    border-radius: 9px;
    font-size: var(--fs-12);
    color: var(--text-2);
    text-align: left;
  }
  .filters button span {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .filters button small {
    margin-left: auto;
    color: var(--text-3);
    font-size: var(--fs-11);
  }
  .filters button:hover {
    background: var(--surface-2);
  }
  .filters button.on {
    background: var(--surface);
    color: var(--text);
    font-weight: 600;
  }
  .list {
    background: var(--surface);
    border: 1px solid var(--line);
    border-radius: 16px;
    padding: 10px 12px;
    display: flex;
    flex-direction: column;
    gap: 6px;
    min-width: 0;
    min-height: 0;
  }
  .add {
    display: flex;
    gap: 6px;
  }
  input {
    flex: 1;
    min-width: 0;
    height: 30px;
    border-radius: 9px;
    border: 1px solid var(--line);
    background: var(--surface-2);
    color: var(--text);
    padding: 0 10px;
    font: inherit;
    font-size: var(--fs-12);
  }
  .add button {
    width: 30px;
    height: 30px;
    border-radius: 9px;
    background: var(--primary-bg);
    color: var(--primary-ink);
    font-weight: 700;
    font-size: var(--fs-16);
  }
  .add button:disabled {
    opacity: 0.45;
  }
  ul {
    list-style: none;
    margin: 0;
    padding: 0;
    flex: 1;
    min-height: 0;
    overflow: auto;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  li {
    display: flex;
    align-items: center;
    border-radius: 9px;
    background: var(--surface-2);
  }
  .item {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 6px 8px;
    font-size: var(--fs-12-5);
    text-align: left;
  }
  .cb {
    width: 15px;
    height: 15px;
    border-radius: 5px;
    border: 2px solid var(--text-3);
    flex: none;
    display: grid;
    place-items: center;
    font-size: var(--fs-10);
  }
  .tx {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .ok .tx {
    color: var(--text-3);
    text-decoration: line-through;
  }
  .ok .cb {
    background: var(--text-2);
    border-color: var(--text-2);
    color: var(--on-green);
  }
  .tag {
    flex: none;
    max-width: 130px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    padding: 2px 7px;
    border-radius: 7px;
    font-size: var(--fs-11);
    color: var(--text-2);
  }
  .tag:hover {
    background: var(--surface);
  }
  .tag.none {
    color: var(--text-3);
    opacity: 0;
  }
  li:hover .tag.none,
  .tag.none:focus-visible {
    opacity: 1;
  }
  select {
    flex: none;
    max-width: 140px;
    height: 24px;
    border-radius: 7px;
    border: 1px solid var(--line);
    background: var(--surface);
    color: var(--text);
    font: inherit;
    font-size: var(--fs-11);
  }
  .x {
    width: 24px;
    flex: none;
    color: var(--text-3);
    opacity: 0;
    font-size: var(--fs-14);
  }
  li:hover .x,
  .x:focus-visible {
    opacity: 1;
  }
  .x:hover {
    color: var(--red);
  }
  .empty {
    background: none;
    color: var(--text-3);
    font-size: var(--fs-12);
    padding: 4px 0;
  }
  footer {
    display: flex;
    align-items: center;
    gap: 8px;
    min-height: 18px;
  }
  .hint,
  .err {
    margin: 0;
    font-size: var(--fs-11);
    color: var(--text-3);
  }
  .err {
    color: var(--text-2);
  }
  .clear {
    margin-left: auto;
    font-size: var(--fs-11);
    color: var(--text-2);
    padding: 2px 6px;
    border-radius: 7px;
  }
  .clear:hover {
    background: var(--surface-2);
  }
</style>
