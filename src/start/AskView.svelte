<script lang="ts">
  // Zody'ye sor (Tab): örnek sorular ya da bu açılıştaki konuşma. Onay menüden verilmez, "Adada gör" adayı açar.
  import { tick } from 'svelte';
  import { ASK_CARD_TEXT } from '../lib/ask';
  import Zody from '../mascot/Zody.svelte';
  import { onIsland, sd } from './data.svelte';

  let { examples, sel, onsel, onask }: { examples: readonly string[]; sel: number; onsel: (i: number) => void; onask: (text: string) => void } = $props();

  let log = $state<HTMLElement>();
  $effect(() => {
    void [sd.chat?.items.length, sd.chat?.items.at(-1)?.text, sd.chat?.busy];
    void tick().then(() => log && (log.scrollTop = log.scrollHeight));
  });
</script>

{#if sd.chat}
  <div class="s-card log" bind:this={log} aria-live="polite">
    {#each sd.chat.items as m (m.id)}
      {#if m.me}<p class="me">{m.text}</p>
      {:else}
        <div class="it">
          <Zody size={26} mood={m.tone === 'error' ? 'error' : 'idle'} />
          <div>
            {#if m.text}<p>{m.text}</p>{/if}
            {#if m.card}<p class="card"><b>{m.card.summary}</b><small>{m.card.state === 'waiting' ? 'Onayını bekliyor' : ASK_CARD_TEXT[m.card.state]}</small></p>{/if}
            {#if m.more || m.card?.state === 'waiting'}<button class="s-btn" onclick={() => onIsland('zody')}>Adada gör</button>{/if}
          </div>
        </div>
      {/if}
    {/each}
    {#if sd.chat.busy}<div class="it"><Zody size={26} /><p class="s-sub">Zody bakıyor…</p></div>{/if}
  </div>
{:else}
  <div class="s-card rows" role="listbox" aria-label="Örnek sorular">
    {#each examples as text, i (text)}
      <button class="row" class:on={i === sel} role="option" aria-selected={i === sel} tabindex="-1" onpointermove={() => i !== sel && onsel(i)} onclick={() => onask(text)}><Zody size={30} /><b>{text}</b><em>Örnek</em></button>
    {/each}
  </div>
{/if}

<style>
  .rows,
  .log {
    flex: 1;
    padding: 8px;
  }
  .row {
    width: 100%;
    height: 46px;
    padding: 0 12px;
    border-radius: 12px;
    display: flex;
    align-items: center;
    gap: 12px;
    text-align: left;
    color: var(--text);
  }
  .row.on {
    background: var(--surface-2);
  }
  .row b {
    flex: 1;
    font-size: 14px;
    font-weight: 550;
  }
  .row em {
    color: var(--text-3);
    font-size: 12.5px;
    font-style: normal;
  }
  .log {
    padding: 16px;
    display: flex;
    flex-direction: column;
    gap: 14px;
    overflow-y: auto;
    font-size: 14px;
    line-height: 1.5;
    user-select: text;
  }
  p {
    margin: 0;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }
  .me {
    align-self: flex-end;
    max-width: 78%;
    padding: 8px 13px;
    border-radius: 13px;
    background: var(--surface-3);
  }
  .it {
    display: flex;
    gap: 12px;
    max-width: 88%;
  }
  .it > div {
    min-width: 0;
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 9px;
  }
  .card small {
    display: block;
    color: var(--text-2);
    font-size: 12.5px;
  }
</style>
