<script lang="ts">
  // Bugünkü iş: AI ile geçen süre, değişen satırlar ve son yedi gün.
  import type { WorkCard } from './cards';
  import { onIsland } from './data.svelte';

  let { card, large }: { card: WorkCard; large: boolean } = $props();
</script>

<button class="all" class:large data-nav onclick={() => onIsland('ai')} title="Adada aç">
  <span class="text"><b class="s-cut">{card.title}</b><small class="s-sub" class:s-cut={!large}>{large ? card.detail : card.lines}</small></span>
  <span class="days" aria-hidden="true">
    {#each card.days as d, i (i)}
      <span class:today={d.today}><i><i style:transform="scaleY({Math.max(0.04, d.part)})"></i></i>{#if large}{d.name}{/if}</span>
    {/each}
  </span>
</button>

<style>
  .all {
    flex: 1;
    width: 100%;
    min-width: 0;
    min-height: 0;
    display: flex;
    align-items: center;
    gap: 14px;
    text-align: left;
  }
  .large {
    flex-direction: column;
    align-items: stretch;
    gap: 12px;
  }
  .text {
    flex: 1;
    min-width: 0;
  }
  .large .text {
    flex: none;
  }
  b {
    color: var(--text);
    font-size: 18px;
    font-weight: 640;
    line-height: 1.25;
    letter-spacing: -0.02em;
    font-variant-numeric: tabular-nums;
  }
  .large b {
    font-size: 32px;
    line-height: 1.05;
  }
  small {
    display: block;
    margin-top: 2px;
    line-height: 1.35;
  }
  .large small {
    margin-top: 6px;
  }
  .days {
    flex: none;
    width: 96px;
    height: 46px;
    display: flex;
    gap: 4px;
  }
  .large .days {
    flex: 1;
    width: auto;
    min-height: 0;
    max-height: 92px;
    margin-top: auto;
    gap: 7px;
  }
  .days > span {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 5px;
    color: var(--text-3);
    font-size: 11.5px;
    line-height: 1.2;
    text-align: center;
  }
  .days > span > i {
    flex: 1;
    min-height: 0;
    overflow: hidden;
    border-radius: 4px;
  }
  i > i {
    display: block;
    height: 100%;
    border-radius: 4px 4px 0 0;
    background: var(--wa-20);
    transform-origin: bottom;
  }
  .today {
    color: var(--text);
  }
  .today i > i {
    background: var(--accent);
  }
</style>
