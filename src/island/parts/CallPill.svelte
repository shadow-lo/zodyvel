<script lang="ts">
  // Arama yan hapı: ana hapın sağında ayrı küçük hap; üstüne gelince altında (Dock'ta üstünde) kart açılır. Adanın
  // kırpılan kutusunun dışında durur: ses, şarj, bitiş ve bildirim kartları sürerken de kalır, ana hapı kaydırmaz.
  // Gelen aramanın kartı da buradadır: ana hapın altında ortada.
  import { micTargets } from '../../lib/calls';
  import { callBusy, callsLitAt, pressCall } from '../../lib/calls.svelte';
  import CallCard from './CallCard.svelte';
  import CallIcon from './CallIcon.svelte';
  import CallMic from './CallMic.svelte';
  import RingCard from './RingCard.svelte';
  import { WINDOW } from '../levels';
  import { led } from '../../lib/pixel';
  import type { IslandShell } from '../shell/shell.svelte';

  let { s }: { s: IslandShell } = $props();
  const c = $derived(s.calls);
  const targets = $derived(micTargets(c.list));
  const icons = $derived([...c.list].sort((a, b) => a.app.localeCompare(b.app)));
  // Giriş yalnız arama yeni başladıysa oynar; ada kapanınca yeniden çizilen hap hazır gelir.
  const fresh = Date.now() - callsLitAt() < 600;
  const FROM = 740 / 2;
</script>

{#if c.at || c.ring}
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="call-side" class:sq={s.pixel} class:dock={s.dock} class:still={s.reduce} data-tone={s.pixel ? s.pixelTone.id : null} onmouseenter={() => c.hover(true)} onmouseleave={() => c.hover(false)}>
    {#if c.at}
      {@const { pill, card } = c.at}
      <div class="pill" class:fresh style:left={s.dock ? `${pill.x}px` : `calc(50% + ${pill.x - FROM}px)`} style:width="{pill.w}px" style:height="{pill.h}px" role="group" aria-label="Süren arama">
        <span class="icons">{#each icons as i (i.app)}<CallIcon app={i.app} size={15} />{/each}</span>
        <CallMic
          view={c.mic}
          disabled={!targets.length || targets.some(callBusy)}
          why={!targets.length && c.list.length > 1 ? 'Aramalardan birinin mikrofonu bilinmiyor. Karttan tek tek bas.' : ''}
          onpress={() => targets.forEach(app => void pressCall(app, 'mic'))}
        />
        {#if c.time}<time {...led(s.pixel, c.time)}>{c.time}</time>{/if}
      </div>
      {#if card}
        <!-- Hap ile kart arasındaki boşluk da fareyi tutar. -->
        <div class="hold" style:left={s.dock ? `${card.x}px` : `calc(50% + ${card.x - FROM}px)`} style:width="{card.w}px" style:--h="{card.h}px" style:--gap="{s.dock ? pill.y - card.y - card.h : card.y - pill.h}px" style:--pill="{pill.h}px">
          <CallCard calls={c.list} />
        </div>
      {/if}
    {/if}
    {#if c.ring}
      <div class="rings" style:left={s.dock ? `${c.ring.x}px` : `calc(50% + ${c.ring.x - FROM}px)`} style:top={s.dock ? 'auto' : `${c.ring.y}px`} style:bottom={s.dock ? `${WINDOW.h - c.ring.y - c.ring.h}px` : 'auto'} style:width="{c.ring.w}px" style:height="{c.ring.h}px">
        <RingCard calls={c.ringing} />
      </div>
    {/if}
  </div>
{/if}

<style>
  .call-side {
    position: absolute;
    inset: 0;
    pointer-events: none;
    --way: 1;
    --call-card: color-mix(in srgb, var(--island), #fff 5%);
  }
  .dock {
    --way: -1;
  }
  .pill {
    position: absolute;
    top: 0;
    box-sizing: border-box;
    padding: 0 4px 0 7px;
    display: flex;
    align-items: center;
    gap: 4px;
    pointer-events: auto;
    background: var(--island);
    border-radius: 0 0 12px 12px;
    box-shadow: inset 0 0 0 1px var(--wa-5);
    color: var(--text);
  }
  .dock .pill {
    top: auto;
    bottom: 0;
    border-radius: 12px;
  }
  .sq .pill {
    border-radius: 0;
  }
  .fresh {
    animation: call-in 240ms var(--ease) both;
  }
  .icons {
    flex: none;
    display: flex;
  }
  .icons > :global(* + *) {
    margin-left: -6px;
  }
  time {
    flex: 1;
    text-align: center;
    font-size: 12px;
    font-weight: 600;
    font-variant-numeric: tabular-nums;
  }
  .hold {
    position: absolute;
    top: var(--pill);
    box-sizing: border-box;
    height: calc(var(--h) + var(--gap));
    padding-top: var(--gap);
    pointer-events: auto;
    animation: card-in 160ms var(--ease) both;
  }
  .rings {
    position: absolute;
    pointer-events: auto;
    animation: ring-in 200ms var(--ease) both;
  }
  @keyframes ring-in {
    from {
      opacity: 0;
      transform: translateY(calc(-8px * var(--way))) scale(0.97);
    }
  }
  .dock .hold {
    top: auto;
    bottom: var(--pill);
    padding: 0 0 var(--gap);
  }
  @keyframes call-in {
    from {
      opacity: 0;
      transform: translateX(-8px);
    }
  }
  @keyframes card-in {
    from {
      opacity: 0;
      transform: translateY(calc(-4px * var(--way)));
    }
  }
  .still :is(.pill, .hold, .rings) {
    animation: none;
  }
  /* Karttaki ve haptaki düğmeler (CallCard, CallMic, RingCard). */
  .call-side :global(.call-b) {
    transition: scale 120ms var(--ease);
  }
  .call-side :global(.call-b:active:not(:disabled)) {
    scale: 0.95;
  }
  .call-side :global(.call-b:disabled) {
    cursor: default;
    opacity: 0.5;
  }
  .still :global(.call-b) {
    transition: none;
  }
  @media (prefers-reduced-motion: reduce) {
    .pill,
    .hold,
    .rings {
      animation: none;
    }
  }
</style>
