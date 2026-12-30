<script lang="ts">
  // Yan hapın kartı. Arama başına: üstte uygulama (adına basınca açılır) ve süre, altında durumunu yazan geniş mikrofon
  // düğmesi ile yalnız o aramada basılabilen diğerleri.
  import { appName, callTime, micTargets, type Call, type CallError } from '../../lib/calls';
  import { callBusy, callFault, pressCall } from '../../lib/calls.svelte';
  import { led } from '../../lib/pixel';
  import { usePixel } from '../../lib/pixel-look';
  import { seconds } from '../../lib/seconds.svelte';
  import { hasNote } from '../shell/calls.svelte';
  import CallGlyph from './CallGlyph.svelte';
  import CallIcon from './CallIcon.svelte';
  import CallMic from './CallMic.svelte';
  import Px from './Px.svelte';

  let { calls }: { calls: readonly Call[] } = $props();
  const px = usePixel();
  const FAULT: Record<CallError, string> = {
    gone: 'Arama bulunamadı, basılmadı.',
    unsure: 'Düğme bulunamadı, basılmadı.',
    failed: 'Basılamadı. Uygulamadan dene.',
    late: 'Uygulama yanıt vermedi.',
  };
  const note = (c: Call) => {
    const fault = callFault(c.app);
    return fault ? FAULT[fault] : c.mic === null ? 'Mikrofonun durumu şu an bilinmiyor.' : 'Son bilinen durum, kesin değil.';
  };
</script>

<div class="card">
  {#each calls as c (c.app)}
    {@const busy = callBusy(c.app)}
    {@const time = callTime(c.since, seconds.now)}
    <section>
      <div class="head">
        <button class="open" disabled={busy} title="Uygulamayı aç" aria-label="{c.name ?? appName(c.app)}. Uygulamayı aç" onclick={() => void pressCall(c.app, 'open')}>
          <CallIcon app={c.app} size={24} />
          <b>{c.name ?? appName(c.app)}</b>
          <span class="go"><Px name="ne" size={14}><svg viewBox="0 0 16 16" width="13" height="13" aria-hidden="true"><path d="M4.5 11.5l7-7M5.5 4.5h6v6" /></svg></Px></span>
        </button>
        {#if time}<time {...led(!!px?.on, time)}>{time}</time>{/if}
      </div>
      <div class="acts">
        {#if c.can.includes('mic')}<CallMic wide view={{ mic: c.mic, sure: c.sure }} disabled={busy || !micTargets([c]).length} onpress={() => void pressCall(c.app, 'mic')} />{/if}
        {#if c.can.includes('deaf')}
          {@const label = c.deaf === null ? 'Sağırlaştırma durumu bilinmiyor' : c.deaf ? 'Sağırlaştırmayı kapat' : 'Sağırlaştır'}
          <button class="call-b deaf" class:hot={c.sure && c.deaf} class:guess={!c.sure || c.deaf === null} disabled={busy} title={label} aria-label={label} onclick={() => void pressCall(c.app, 'deaf')}>
            <CallGlyph name="head" cut={c.deaf === true} />
          </button>
        {/if}
        {#if c.can.includes('leave')}
          <button class="call-b leave" disabled={busy} title="Aramadan ayrıl" aria-label="Aramadan ayrıl" onclick={() => void pressCall(c.app, 'leave')}>
            <CallGlyph name="hang" size={18} />
          </button>
        {/if}
      </div>
      {#if hasNote(c)}<p class:fault={callFault(c.app) !== null} role="status">{note(c)}</p>{/if}
    </section>
  {/each}
</div>

<style>
  /* Boylar lib/calls.ts cardHeight ile aynı olmalı: tıklanabilir alan oradan hesaplanır. */
  .card {
    box-sizing: border-box;
    width: 100%;
    height: 100%;
    padding: 10px;
    border-radius: 16px;
    background: var(--call-card);
    box-shadow: inset 0 0 0 1px var(--wa-8);
  }
  section + section {
    margin-top: 10px;
    padding-top: 10px;
    border-top: 1px solid var(--line);
  }
  .head {
    height: 28px;
    margin-bottom: 9px;
    padding: 0 2px;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 9px;
  }
  .open {
    min-width: 0;
    height: 100%;
    display: flex;
    align-items: center;
    gap: 9px;
    border-radius: 8px;
    color: var(--text-3);
  }
  .open b {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-size: 13.5px;
    font-weight: 600;
    color: var(--text);
  }
  .go {
    flex: none;
    margin-left: -3px;
  }
  .go svg {
    display: block;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.6;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
  .open:hover:not(:disabled) {
    color: var(--text);
  }
  .open:disabled {
    cursor: default;
  }
  time {
    flex: none;
    font-size: 13px;
    font-variant-numeric: tabular-nums;
    color: var(--text-2);
  }
  .acts {
    height: 40px;
    display: flex;
    gap: 6px;
  }
  .deaf,
  .leave {
    flex: none;
    display: grid;
    place-items: center;
    border-radius: 11px;
  }
  .deaf {
    width: 50px;
    background: var(--surface-2);
    color: var(--text-2);
  }
  .deaf:hover:not(:disabled) {
    background: var(--wa-16);
  }
  .hot {
    --here: color-mix(in srgb, var(--call-card), var(--red) 20%);
    background: var(--here);
    color: var(--red);
  }
  .hot:hover:not(:disabled) {
    --here: color-mix(in srgb, var(--call-card), var(--red) 30%);
    background: var(--here);
  }
  .deaf.guess {
    --here: var(--call-card);
    background: none;
    box-shadow: inset 0 0 0 1px var(--text-3);
  }
  .deaf.guess:hover:not(:disabled) {
    background: var(--wa-9);
  }
  .leave {
    width: 58px;
    background: var(--red);
    color: var(--on-red);
  }
  .leave:hover:not(:disabled) {
    background: color-mix(in srgb, var(--red), #fff 14%);
  }
  p {
    height: 16px;
    margin: 7px 2px 0;
    font-size: 11.5px;
    line-height: 16px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    color: var(--text-2);
  }
  .fault {
    color: var(--red);
  }
  :global(.call-side.sq) :is(.card, .open, .deaf, .leave) {
    border-radius: 0;
  }
</style>
