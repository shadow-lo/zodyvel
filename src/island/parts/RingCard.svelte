<script lang="ts">
  // Gelen arama kartı: arayan, uygulaması ve iki düğme. Düğmeler okunamıyorsa (Discord tepside) yalnız uygulama açılır.
  // Bir kez belirir, sonra durur; arama kesilince Rust listeyi boşaltır.
  import { FAULT, appName, type CallApp, type Incoming } from '../../lib/calls';
  import { callBusy, callFault, pressCall } from '../../lib/calls.svelte';
  import CallGlyph from './CallGlyph.svelte';
  import CallIcon from './CallIcon.svelte';

  let { calls }: { calls: readonly Incoming[] } = $props();
  const FROM: Record<CallApp, string> = { discord: 'Discord araması', whatsapp: 'WhatsApp araması' };
  const YES: Record<CallApp, string> = { discord: 'Katıl', whatsapp: 'Kabul et' };
  const OPEN: Record<CallApp, string> = { discord: "Discord'u aç", whatsapp: "WhatsApp'ı aç" };
  const under = (c: Incoming) => {
    const fault = callFault(c.app);
    return fault ? FAULT[fault] : c.name ? FROM[c.app] : 'Gelen arama';
  };
</script>

<div class="ring" role="alert">
  {#each calls as c (c.app)}
    {@const busy = callBusy(c.app)}
    <section>
      <div class="who">
        <CallIcon app={c.app} size={34} />
        <span><b>{c.name ?? appName(c.app)}</b><small class:fault={callFault(c.app) !== null}>{under(c)}</small></span>
      </div>
      <div class="acts">
        {#if c.can.includes('reject')}
          <button class="call-b no" disabled={busy} onclick={() => void pressCall(c.app, 'reject')}>Reddet</button>
        {/if}
        {#if c.can.includes('accept')}
          <button class="call-b yes" disabled={busy} onclick={() => void pressCall(c.app, 'accept')}><CallGlyph name="answer" />{YES[c.app]}</button>
        {:else}
          <button class="call-b go" disabled={busy} onclick={() => void pressCall(c.app, 'open')}>{OPEN[c.app]}</button>
        {/if}
      </div>
    </section>
  {/each}
</div>

<style>
  /* Boylar lib/calls.ts ringHeight ile aynı olmalı: tıklanabilir alan oradan hesaplanır. */
  .ring {
    box-sizing: border-box;
    width: 100%;
    height: 100%;
    padding: 10px;
    border-radius: 16px;
    background: var(--call-card);
    box-shadow: inset 0 0 0 1px var(--wa-8);
    color: var(--text);
  }
  section + section {
    margin-top: 10px;
    padding-top: 10px;
    border-top: 1px solid var(--line);
  }
  .who {
    height: 36px;
    margin-bottom: 10px;
    padding: 0 2px;
    display: flex;
    align-items: center;
    gap: 10px;
  }
  .who span:last-child {
    min-width: 0;
    flex: 1;
  }
  b,
  small {
    display: block;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  b {
    font-size: 13.5px;
    font-weight: 600;
    line-height: 18px;
  }
  small {
    font-size: 12px;
    line-height: 16px;
    color: var(--text-2);
  }
  .fault {
    color: var(--red);
  }
  .acts {
    height: 40px;
    display: flex;
    gap: 6px;
  }
  button {
    min-width: 0;
    flex: 1;
    padding: 0 10px;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 8px;
    border-radius: 11px;
    font-size: 13px;
    font-weight: 600;
    white-space: nowrap;
  }
  .no {
    flex: 0 1 auto;
    min-width: 96px;
    background: color-mix(in srgb, var(--red) 20%, transparent);
    color: var(--red);
  }
  .no:hover:not(:disabled) {
    background: color-mix(in srgb, var(--red) 32%, transparent);
  }
  .yes {
    --here: var(--green);
    background: var(--green);
    color: var(--on-green);
  }
  .yes:hover:not(:disabled) {
    background: color-mix(in srgb, var(--green), #fff 22%);
  }
  .go {
    background: var(--surface-2);
  }
  .go:hover:not(:disabled) {
    background: var(--wa-16);
  }
  :global(.call-side.sq) :is(.ring, button) {
    border-radius: 0;
  }
</style>
