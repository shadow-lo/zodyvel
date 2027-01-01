<script lang="ts">
  // Zody'nin parçası: oturumların bir cümlesi ve adaya geçiş. Onay buradan verilmez, "Adada gör" adayı açar.
  import Zody from '../mascot/Zody.svelte';
  import { onIsland, sd } from './data.svelte';
  import { zodyLine } from './model';

  let { onask }: { onask: () => void } = $props();
  const line = $derived(zodyLine(sd.agents, sd.now));
</script>

<div class="s-head">
  <Zody mood={line.mood} size={52} />
  <span><h3>{line.title}</h3><small class="s-cut s-sub" title={line.sub}>{line.sub}</small></span>
</div>
{#if line.rows.length}
  <ul>
    {#each line.rows as r (r.id)}<li><i class={r.tone}></i><span class="s-cut"><b>{r.project}</b> {r.text}</span></li>{/each}
  </ul>
{/if}
<div class="acts">
  {#if !sd.closedTabs.has('ai')}<button class="s-btn" class:main={line.waiting} data-nav onclick={() => onIsland('ai')}>Adada gör</button>{/if}
  <button class="s-btn" data-nav onclick={onask}>Zody’ye yaz</button>
</div>

<style>
  ul {
    margin: 13px 0 0;
    padding: 0;
    list-style: none;
    display: grid;
    gap: 7px;
    color: var(--text-2);
    font-size: 12.5px;
  }
  li {
    display: flex;
    align-items: center;
    gap: 9px;
    min-width: 0;
  }
  li b {
    margin-right: 4px;
    font-weight: 550;
    color: var(--text);
  }
  i {
    flex: none;
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--text-3);
  }
  .wait {
    background: var(--st-approval);
  }
  .work {
    background: var(--st-working);
  }
  .done {
    background: var(--st-done);
  }
  .error {
    background: var(--st-error);
  }
  .acts {
    margin-top: auto;
    padding-top: 12px;
    display: flex;
    gap: 7px;
  }
</style>
