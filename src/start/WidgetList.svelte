<script lang="ts">
  // Düzenlenirken uygulamaların yerine gelen widget listesi: tıklama ekler ya da kaldırır, sürükleme istenen yere koyar.
  // Modülü kapalı olanlar listede yok.
  import StartIcon from './StartIcon.svelte';
  import type { Board } from './board.svelte';
  import type { Feeds } from './model';
  import { usable, WIDGETS } from './widgets';

  let { look, board, on }: { look: 'island' | 'band'; board: Board; on: Feeds } = $props();
</script>

<div class="list {look}" role="group" aria-label="Widget listesi">
  {#each WIDGETS.filter(w => usable(w.id, on)) as w (w.id)}
    {@const has = board.ids.includes(w.id)}
    <button class:has data-lib data-nav aria-pressed={has} aria-label="{w.name}: {has ? 'kaldır' : 'ekle'}" onpointerdown={e => board.press(e, w.id, 'list')} onclick={() => board.toggle(w.id)}>
      <span class="pic"><StartIcon name={w.id} size={22} /></span>
      <span class="mark"><StartIcon name={has ? 'check' : 'plus'} size={12} /></span>
      <span class="s-cut">{w.name}</span>
    </button>
  {/each}
</div>

<style>
  .list {
    display: grid;
    grid-template-columns: repeat(7, minmax(0, 1fr));
    gap: 4px;
  }
  .band {
    margin: auto 0;
    gap: 8px 4px;
  }
  button {
    position: relative;
    min-width: 0;
    padding: 13px 4px 10px;
    border-radius: 15px;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 9px;
    color: var(--text-2);
    font-size: 12.5px;
    touch-action: none;
  }
  button:hover {
    background: var(--surface);
    color: var(--text);
  }
  .s-cut {
    max-width: 100%;
  }
  .pic {
    width: 44px;
    height: 44px;
    border-radius: 13px;
    display: grid;
    place-items: center;
    background: var(--surface-2);
    color: var(--text);
  }
  .has {
    color: var(--text);
  }
  .has .pic {
    background: var(--accent);
    color: var(--on-accent);
  }
  .mark {
    position: absolute;
    left: 50%;
    top: 7px;
    width: 19px;
    height: 19px;
    margin-left: 13px;
    border-radius: 50%;
    display: grid;
    place-items: center;
    background: #3a3d4a;
    color: #fff;
  }
</style>
