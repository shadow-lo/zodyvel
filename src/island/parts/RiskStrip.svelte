<script lang="ts">
  // Riskli komut uyarısı (eskiz design/riskli-komut.html A): onay kartında komutun üstünde durur; neyin silineceğini,
  // hangi gerçek dosyanın değişeceğini ya da hangi dalın üstüne yazılacağını söyler. Durağandır.
  import { reveal, riskLine } from '../../lib/approval';
  import { data } from '../../lib/store.svelte';
  import type { ApprovalRisk } from '../../lib/types';

  interface Props {
    risks: ApprovalRisk[];
    /** Mini kart: en çok iki kısa satır; tamamı ayrıntıda. */
    mini?: boolean;
    /** Kayan kutu: kart, uyarının sonuna inilip inilmediğine bakar. */
    el?: HTMLElement;
    onscroll?: () => void;
  }
  let { risks, mini = false, el = $bindable(), onscroll }: Props = $props();
  const lines = $derived((mini && risks.length > 2 ? risks.slice(0, 1) : risks).map(riskLine));
  const rest = $derived(risks.length - lines.length);

  // Piksel temada simge de karelerden: her satır bir sıra, # dolu.
  const DOTS = '.....#..... ....###.... ....###.... ...##.##... ...##.##... ..###.###.. ..###.###.. .####.####. .#########. #####.##### ###########'.split(' ');
  const PIXELS = DOTS.map((row, y) => [...row].map((c, x) => (c === '#' ? `M${x} ${y}h.84v.84h-.84z` : '')).join('')).join('');
</script>

<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
<div class="risk" class:mini role="note" aria-label="Riskli istek" tabindex={!mini && risks.length > 2 ? 0 : undefined} bind:this={el} {onscroll}>
  {#if data.settings.appearance.layout === 'pixel'}
    <svg viewBox="0 0 11 11" aria-hidden="true"><path fill="currentColor" d={PIXELS} /></svg>
  {:else}
    <svg viewBox="0 0 16 16" aria-hidden="true">
      <path d="M8 1.8 15 14H1L8 1.8Z" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linejoin="round" />
      <path d="M8 6.2v3.6M8 11.6v.4" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" />
    </svg>
  {/if}
  <div class="lines">
    {#each lines as line, i (i)}
      <p><b>{line.what}:</b> {#if line.path}<span class="path mono">{reveal(line.path)}</span>{:else}{reveal(line.text)}{/if}</p>
    {/each}
    {#if rest > 0}<p class="rest">+{rest} risk daha</p>{/if}
  </div>
</div>

<style>
  .risk {
    display: flex;
    gap: 10px;
    padding: 7px 11px;
    border-radius: 9px;
    background: color-mix(in srgb, var(--risk) 15%, transparent);
    /* Çok riskte düğmeler ekrandan taşmasın: uyarı kendi içinde kayar. */
    max-height: 92px;
    overflow-y: auto;
    overscroll-behavior: contain;
    scrollbar-width: thin;
  }
  .mini p {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  svg {
    flex: none;
    width: 16px;
    height: 16px;
    margin-top: 1px;
    color: var(--risk);
  }
  .lines {
    min-width: 0;
    display: grid;
    gap: 2px;
  }
  p {
    margin: 0;
    font-size: var(--fs-12);
    line-height: 1.4;
    color: var(--text);
    overflow-wrap: anywhere;
  }
  b {
    font-weight: 650;
  }
  .path {
    font-size: var(--fs-11-5);
  }
  .rest {
    color: var(--text-2);
  }
  :global([data-theme='pixel']) .risk {
    border-radius: 6px;
  }
</style>
