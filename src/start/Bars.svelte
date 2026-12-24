<script lang="ts">
  // Adı, değeri ve çubuğu olan satırlar (Kalan hak, Bilgisayar). Çubuk transform ile dolar, kendiliğinden oynamaz.
  import type { Bar } from './cards';
  import { TONE } from './model';

  let { rows }: { rows: readonly Bar[] } = $props();
</script>

<div class="rows">
  {#each rows as r (r.key)}
    <div>
      <span><span class="s-cut">{r.name}</span><b>{r.value}</b></span>
      <i><i style:transform="scaleX({r.part})" style:background={TONE[r.tone]}></i></i>
    </div>
  {/each}
</div>

<style>
  .rows {
    display: grid;
    gap: 9px;
  }
  .rows > div > span {
    display: flex;
    justify-content: space-between;
    gap: 10px;
    color: var(--text-2);
    font-size: 12.5px;
    line-height: 1.35;
  }
  b {
    flex: none;
    color: var(--text);
    font-weight: 600;
    font-variant-numeric: tabular-nums;
  }
  div > i {
    height: 5px;
    margin-top: 5px;
    border-radius: 3px;
    display: block;
    overflow: hidden;
    background: var(--surface-3);
  }
  i > i {
    display: block;
    height: 100%;
    border-radius: inherit;
    transform-origin: left;
  }
</style>
