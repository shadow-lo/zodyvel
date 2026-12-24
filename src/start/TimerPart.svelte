<script lang="ts">
  // Sayaç: Bugün'deki Zodymetre. Sayım Rust'ta işler, menü kapansa da sürer; saniye saati yalnız sayaç çalışırken ve bu
  // karo çiziliyken kurulur.
  import Key from './Key.svelte';
  import { usePixel } from '../lib/pixel-look';
  import { ledText } from './pixel-start';
  import Ring from './Ring.svelte';
  import { timerCard } from './cards';
  import { onIsland, runTimer, sd } from './data.svelte';
  import { seconds, tickSeconds } from '../lib/seconds.svelte';
  import type { Size } from './widgets';

  let { size }: { size: Size } = $props();
  const px = usePixel();
  const meters = $derived(sd.today?.meters ?? []);
  const busy = $derived(meters.some(m => m.endsAt !== null));
  $effect(() => {
    if (busy) return tickSeconds();
  });
  const card = $derived(timerCard(meters, busy ? seconds.now : 0));
  const color = $derived(card.running ? card.color || 'var(--accent)' : 'var(--text)');
</script>

{#snippet play()}
  <button class="play" data-nav disabled={!sd.today} onclick={() => runTimer(card.id, !card.running)} aria-label={card.act} title={card.act}><Key name={card.running ? 'pause' : 'play'} /></button>
{/snippet}

{#if size === 'S'}
  <button class="mini" data-nav onclick={() => onIsland('meters')} title="Adada aç"><Ring part={card.part} size={32} {color} /><b class="s-cut" {...ledText(!!px?.on, card.title)}>{card.title}</b><small class="s-cut">{card.name}</small></button>
{:else}
  <div class="row" class:large={size === 'L'}>
    <Ring part={card.part} size={size === 'L' ? 104 : 50} {color} />
    <div class="text">
      <button data-nav onclick={() => onIsland('meters')} title="Adada aç"><b class="s-cut" {...ledText(!!px?.on, card.title)}>{card.title}</b><small class="s-cut s-sub">{size === 'L' ? card.name : card.sub}</small></button>
      {#if size === 'L'}{@render play()}{/if}
    </div>
    {#if size === 'M'}{@render play()}{/if}
  </div>
{/if}

<style>
  .mini {
    flex: 1;
    min-width: 0;
    min-height: 0;
    display: flex;
    flex-direction: column;
    color: var(--text-2);
    text-align: left;
  }
  .mini b {
    max-width: 100%;
    margin-top: auto;
    font-size: 19px;
    line-height: 1.15;
  }
  .mini small {
    max-width: 100%;
    margin-top: 2px;
    font-size: 12px;
    line-height: 1.3;
  }
  .mini:hover small {
    color: var(--text);
  }
  .row {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 13px;
  }
  .large {
    justify-content: center;
    gap: 20px;
  }
  .text {
    flex: 1;
    min-width: 0;
  }
  .large .text {
    flex: 0 1 auto;
  }
  .text > button:first-child {
    display: block;
    max-width: 100%;
    text-align: left;
  }
  b {
    color: var(--text);
    font-size: 22px;
    font-weight: 640;
    line-height: 1.2;
    letter-spacing: -0.025em;
    font-variant-numeric: tabular-nums;
  }
  .large b {
    font-size: 32px;
  }
  .play {
    flex: none;
    width: 36px;
    height: 36px;
    border-radius: 50%;
    display: grid;
    place-items: center;
    background: var(--text);
    color: var(--on-bright);
  }
  .large .play {
    margin-top: 11px;
  }
  .play:hover {
    background: #fff;
  }
  .play:disabled {
    opacity: 0.35;
  }
</style>
