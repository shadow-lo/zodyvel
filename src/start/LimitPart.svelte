<script lang="ts">
  // Kalan hak: 5 saatlik ve haftalık hak (masaüstündeki Limit kartının verisi).
  import { usePixel } from '../lib/pixel-look';
  import { ledText } from './pixel-start';
  import Bars from './Bars.svelte';
  import type { LimitCard } from './cards';
  import { onIsland } from './data.svelte';
  import { TONE } from './model';

  let { card, large }: { card: LimitCard; large: boolean } = $props();
  const px = usePixel();
</script>

<button class="all" data-nav onclick={() => onIsland('ai')} title="Adada aç">
  {#if large}
    <span class="big"><strong {...ledText(!!px?.on, card.title)}>{card.title}</strong><small class="s-cut">{card.sub}</small></span>
    <span class="s-sub say" style:color={card.tone === 'ok' ? undefined : TONE[card.tone]}>{card.say}</span>
    {#if card.reset}<span class="s-sub s-cut">{card.reset}</span>{/if}
    {#if card.rest.length}<div class="low"><Bars rows={card.rest} /></div>{/if}
  {:else}<div class="mid"><Bars rows={card.rows} /></div>{/if}
</button>

<style>
  .all {
    flex: 1;
    width: 100%;
    min-width: 0;
    min-height: 0;
    display: flex;
    flex-direction: column;
    align-items: stretch;
    text-align: left;
  }
  .mid {
    margin: auto 0;
  }
  .big {
    display: flex;
    align-items: baseline;
    gap: 9px;
  }
  strong {
    font-size: 44px;
    font-weight: 640;
    line-height: 1;
    letter-spacing: -0.04em;
    font-variant-numeric: tabular-nums;
  }
  small {
    min-width: 0;
    color: var(--text-2);
    font-size: 13px;
  }
  .say {
    margin-top: 9px;
  }
  .low {
    margin-top: auto;
  }
</style>
