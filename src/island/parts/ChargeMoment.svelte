<script lang="ts">
  // Şarj anı (Aya Notch'tan yalnız fikir): kapalı adanın çentiği kısa bir an kapsül olur. Takınca yeşil
  // yıldırım "çakar", pil hücresi yüzdeye dolar, yanında saat; çıkarınca sessiz gri hâli; dolunca "Doldu".
  // Hareket yalnız transform/opacity ve bir kez oynar (boşta animasyon yok). Hareket "Kapalı"da hiç oynamaz,
  // "Az"da yalnız kısa bir belirme kalır.
  import { chargeLabel, type ChargeView } from '../../lib/charge';

  let { view, reduce = false, less = false }: { view: ChargeView; reduce?: boolean; less?: boolean } = $props();
</script>

<div class="chg {view.kind}" class:still={reduce} class:less={less && !reduce} role="status" aria-label={chargeLabel(view)}>
  <span class="bolt" aria-hidden="true">
    {#if view.kind !== 'unplug'}<i class="halo"></i>{/if}
    <svg viewBox="0 0 24 24"><path d="M13.2 2.5 5 13.4h6.1l-1.3 8.1 8.2-10.9h-6.1z" /></svg>
  </span>
  {#if view.kind === 'full'}
    <span class="txt">
      <b>Doldu</b>
      <small>kabloyu çıkarabilirsin</small>
    </span>
  {:else}
    <span class="pct">%{view.percent}</span>
    <span class="cell" aria-hidden="true"><i style:--v={Math.max(0.04, view.percent / 100)}></i></span>
  {/if}
  <span class="clock">{view.clock}</span>
</div>

<style>
  .chg {
    --c: var(--green);
    height: 36px;
    display: flex;
    align-items: center;
    gap: 9px;
    padding: 0 calc(16px + var(--pv-room, 0px)) 0 10px;
    width: max-content;
    min-width: 200px;
    margin: 0 auto;
    background: var(--island);
    border-radius: calc(18px * var(--top-r, 0)) calc(18px * var(--top-r, 0)) 18px 18px;
    box-shadow: 0 0 0 1px var(--wa-5);
    color: #fff;
    /* Üstten düşerek gelir: çentik kabı büyürken içerik hafif yukarıdan yerine oturur. */
    animation: drop 380ms var(--spring) both;
  }
  .unplug {
    --c: var(--text-2);
  }
  .bolt {
    position: relative;
    width: 22px;
    height: 22px;
    flex: none;
    display: grid;
    place-items: center;
    border-radius: 50%;
    background: color-mix(in srgb, var(--c) 18%, transparent);
  }
  .bolt svg {
    position: relative;
    width: 15px;
    height: 15px;
    fill: var(--c);
    animation: zap 560ms var(--spring) 90ms both;
  }
  .unplug .bolt svg {
    fill: none;
    stroke: var(--c);
    stroke-width: 1.8;
    stroke-linejoin: round;
    animation: soft 300ms var(--ease) 60ms both;
  }
  /* Tek seferlik yeşil halka: yıldırım çakınca dışa yayılıp söner. */
  .halo {
    position: absolute;
    inset: 0;
    border-radius: 50%;
    background: radial-gradient(circle, color-mix(in srgb, var(--c) 70%, transparent) 0 45%, transparent 72%);
    opacity: 0;
    animation: halo 760ms var(--ease) 140ms both;
  }
  .pct,
  .clock {
    font-size: var(--fs-13-5);
    font-weight: 650;
    font-variant-numeric: tabular-nums;
    animation: rise 320ms var(--ease) 150ms both;
  }
  .pct {
    min-width: 34px;
  }
  .unplug .pct {
    color: var(--text-2);
  }
  .cell {
    position: relative;
    width: 34px;
    height: 13px;
    flex: none;
    border-radius: 4px;
    box-shadow: inset 0 0 0 1.5px var(--wa-13, rgb(255 255 255 / 0.22));
    padding: 2.5px;
    animation: rise 320ms var(--ease) 170ms both;
  }
  .cell::after {
    content: '';
    position: absolute;
    right: -3.5px;
    top: 4px;
    width: 2px;
    height: 5px;
    border-radius: 0 2px 2px 0;
    background: var(--wa-13, rgb(255 255 255 / 0.22));
  }
  .cell i {
    display: block;
    height: 100%;
    border-radius: 2px;
    background: var(--c);
    transform-origin: left;
    transform: scaleX(var(--v));
    animation: fill 620ms var(--ease) 200ms both;
  }
  .txt {
    display: flex;
    align-items: baseline;
    gap: 7px;
    white-space: nowrap;
    animation: rise 320ms var(--ease) 150ms both;
  }
  .txt b {
    font-size: var(--fs-13-5);
    font-weight: 650;
    color: var(--c);
  }
  .txt small {
    font-size: var(--fs-12);
    color: var(--text-2);
  }
  .clock {
    margin-left: auto;
    padding-left: 11px;
    border-left: 1px solid var(--wa-13, rgb(255 255 255 / 0.18));
    color: var(--text-2);
    animation-delay: 230ms;
  }

  @keyframes drop {
    from {
      opacity: 0;
      transform: translateY(calc(-14px * var(--way, 1))) scale(0.96);
    }
    to {
      opacity: 1;
      transform: none;
    }
  }
  @keyframes zap {
    0% {
      opacity: 0;
      transform: scale(0.3) rotate(-18deg);
    }
    60% {
      opacity: 1;
      transform: scale(1.22) rotate(6deg);
    }
    100% {
      opacity: 1;
      transform: none;
    }
  }
  @keyframes soft {
    from {
      opacity: 0;
      transform: scale(0.8);
    }
    to {
      opacity: 1;
      transform: none;
    }
  }
  @keyframes halo {
    0% {
      opacity: 0;
      transform: scale(0.6);
    }
    35% {
      opacity: 0.9;
    }
    100% {
      opacity: 0;
      transform: scale(2.1);
    }
  }
  @keyframes rise {
    from {
      opacity: 0;
      transform: translateY(5px);
    }
    to {
      opacity: 1;
      transform: none;
    }
  }
  @keyframes fill {
    from {
      transform: scaleX(0);
    }
    to {
      transform: scaleX(var(--v));
    }
  }

  /* Hareket "Az": yalnız kapsülün kısa belirmesi; parçalar yerinde gelir, halka yok. */
  .less,
  .less * {
    animation-duration: 160ms !important;
    animation-delay: 0ms !important;
  }
  .less {
    animation-name: fadein;
  }
  .less .bolt svg,
  .less .pct,
  .less .cell,
  .less .cell i,
  .less .txt,
  .less .clock {
    animation-name: fadein;
  }
  .less .halo {
    display: none;
  }
  @keyframes fadein {
    from {
      opacity: 0;
    }
    to {
      opacity: 1;
    }
  }
  /* Hareket "Kapalı": hiçbir şey oynamaz. */
  .still,
  .still * {
    animation: none !important;
  }
  .still .halo {
    display: none;
  }
</style>
