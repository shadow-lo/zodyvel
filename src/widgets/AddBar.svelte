<script lang="ts">
  // Masaüstü düzenleme çubuğu: ne yapıldığı, eklenebilecek widget'lar, sıfırla ve Bitti.
  import AddList from './AddList.svelte';
  import type { WidgetId } from './model';

  interface Props {
    title: string;
    hint: string;
    ids: readonly WidgetId[];
    add: (id: WidgetId) => void;
    reset: () => void;
    done: () => void;
  }
  let { title, hint, ids, add, reset, done }: Props = $props();
</script>

<section class="edit-bar" aria-label={title}>
  <div class="tx"><b>{title}</b><small>{hint}</small></div>
  {#if ids.length}<AddList {ids} {add} />{/if}
  <button type="button" onclick={reset}>Yeniden diz</button>
  <button type="button" class="done" onclick={done}>Bitti</button>
</section>

<style>
  .edit-bar {
    display: flex;
    align-items: center;
    gap: 8px;
    width: max-content;
    max-width: min(1080px, 92vw);
    box-sizing: border-box;
    padding: 10px 10px 10px 18px;
    border-radius: 22px;
    background: var(--island);
    box-shadow:
      inset 0 0 0 1px var(--line-strong),
      0 12px 32px rgb(0 0 0 / 0.35);
    color: var(--text);
    font-size: 13px;
  }
  .tx {
    flex: none;
    display: grid;
    margin-right: 8px;
  }
  .tx small {
    font-size: 11.5px;
    color: var(--text-2);
  }
  button {
    flex: none;
    height: 32px;
    padding: 0 12px;
    border: 0;
    border-radius: 16px;
    background: var(--surface-2);
    color: var(--text);
    font: inherit;
    font-size: 12.5px;
    font-weight: 600;
    white-space: nowrap;
    cursor: pointer;
  }
  button:hover {
    background: var(--surface-3);
  }
  .done {
    padding: 0 18px;
    background: var(--accent);
    color: var(--on-accent);
  }
  .done:hover {
    background: var(--accent-2);
  }
  button:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 2px;
  }
</style>
