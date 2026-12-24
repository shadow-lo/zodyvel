<script lang="ts">
  // Su kartı, "saatli bardak" (lib/water.ts): çentik Bitiş kartı boyunda açılır. Bardaktaki çizgi şu an nerede olman
  // gerektiğidir. Bardağa ya da "İçtim"e dokununca bir damla düşer, su yeni seviyesine yükselir, kısa bir süre "Geri al"
  // görünür ve kart kapanır. Yalnız transform/opacity; boşta hareket yok (her animasyon bir kez oynar). Azaltılmış
  // hareketle hiç animasyon yok, seviye doğrudan değişir.
  import { fadeText } from '../../lib/fade-text';
  import { waterFill } from '../../lib/home';
  import type { FinishAction, Notice } from '../../lib/notice';

  interface Props {
    notice: Notice;
    reduce?: boolean;
    onaction: (action: FinishAction) => void;
  }
  let { notice, reduce = false, onaction }: Props = $props();

  const fin = $derived(notice.finish?.kind === 'water' ? notice.finish : null);
  const goal = $derived(fin?.goal ?? 8);
  const glasses = $derived(fin?.glasses ?? 0);
  const drank = $derived(fin?.drank ?? false);
  const level = $derived(waterFill(glasses, goal));
  const pace = $derived(fin?.pace ?? 0);
</script>

<div class="wat" class:drank class:still={reduce}>
  <span class="gl" aria-hidden="true"></span>
  <button class="glass" onclick={() => onaction('drink')} disabled={drank} aria-label="Bir bardak içtim">
    <span class="cup" aria-hidden="true">
      <span class="rise">
        <span class="water" style:transform="translateY({(1 - level) * 100}%)">
          <svg viewBox="0 0 400 24" preserveAspectRatio="none"><path d="M0 14C60 0 120 0 200 12S340 24 400 10V24H0z" /></svg>
        </span>
      </span>
      {#if !drank && level < 1}<i class="mark" style:transform="translateY({(1 - pace) * 100}%)"></i>{/if}
    </span>
    {#key drank}
      {#if !reduce}<i class="drop"></i>{/if}
    {/key}
    {#if drank && !reduce}
      <i class="ripple"></i>
      <i class="spk s1"></i><i class="spk s2"></i><i class="spk s3"></i>
    {/if}
  </button>
  <span class="txt">
    {#key notice.title}<b class="title">{notice.title}</b>{/key}
    <span class="dt" use:fadeText={notice.detail}>{notice.detail}</span>
  </span>
  <span class="btns">
    {#if drank}
      <button class="btn" onclick={() => onaction('undo')}>Geri al</button>
    {:else}
      <button class="btn" onclick={() => onaction('later')}>15 dk sonra</button>
      <button class="btn ok" onclick={() => onaction('drink')}>İçtim</button>
    {/if}
  </span>
  <span class="frame" aria-hidden="true"></span>
</div>

<style>
  .wat {
    --k: #4f9dff;
    position: relative;
    width: 100%;
    height: 100%;
    display: flex;
    align-items: center;
    gap: 14px;
    padding: 4px 18px 10px 16px;
    border-radius: calc(22px * var(--top-r, 0)) calc(22px * var(--top-r, 0)) 22px 22px;
    overflow: hidden;
  }
  .gl {
    position: absolute;
    inset: 0;
    background: radial-gradient(55% 110% at 22% 120%, color-mix(in srgb, var(--k) 24%, transparent), transparent 70%);
    pointer-events: none;
  }
  .frame {
    position: absolute;
    inset: 0;
    border: 2px solid var(--k);
    border-top: 0;
    border-radius: inherit;
    box-shadow: inset 0 -8px 16px -8px var(--k);
    -webkit-mask-image: linear-gradient(to bottom, transparent, #000 50%);
    mask-image: linear-gradient(to bottom, transparent, #000 50%);
    pointer-events: none;
    transform-origin: top;
  }
  /* Dock'taki kartın üstü de serbest: çerçeve dört kenarda. */
  :global(.at-dock) .frame {
    border-top: 2px solid var(--k);
    -webkit-mask-image: none;
    mask-image: none;
  }
  .glass {
    position: relative;
    width: 48px;
    height: 68px;
    flex: none;
    border-radius: 9px 9px 16px 16px;
    transition: transform var(--t-base) var(--spring);
  }
  .glass:not(:disabled):hover {
    transform: translateY(-2px) scale(1.04);
  }
  .glass:not(:disabled):active {
    transform: scale(0.94);
  }
  .cup {
    position: absolute;
    inset: 0;
    border-radius: inherit;
    overflow: hidden;
    background: rgb(255 255 255 / 0.06);
  }
  /* Kenar suyun üstünde kalsın. */
  .cup::after {
    content: '';
    position: absolute;
    inset: 0;
    border-radius: inherit;
    box-shadow: inset 0 0 0 2px rgb(255 255 255 / 0.7);
  }
  .rise,
  .water,
  .mark {
    position: absolute;
    inset: 0;
  }
  .water {
    background: var(--k);
    transition: transform 700ms var(--spring);
  }
  .water svg {
    position: absolute;
    left: 0;
    bottom: calc(100% - 0.5px);
    width: 100%;
    height: 6px;
    fill: var(--k);
  }
  /* Şu an nerede olman gerektiği. */
  .mark {
    border-top: 1.5px dashed #fff;
  }
  .drop,
  .ripple,
  .spk {
    position: absolute;
    pointer-events: none;
  }
  /* Damla: bardağın üstünden düşer ve suya girince kaybolur. */
  .drop {
    left: 50%;
    top: 4px;
    width: 8px;
    height: 11px;
    margin-left: -4px;
    background: var(--k);
    border-radius: 50% 50% 50% 50% / 62% 62% 38% 38%;
    opacity: 0;
    animation: zw-drop 620ms cubic-bezier(0.5, 0, 0.75, 0.4) 120ms both;
  }
  .ripple {
    left: 50%;
    top: 50%;
    width: 46px;
    height: 46px;
    margin: -23px 0 0 -23px;
    border: 2px solid var(--k);
    border-radius: 50%;
    opacity: 0;
    animation: zw-ripple 700ms var(--ease) 520ms both;
  }
  .spk {
    left: 50%;
    top: 40%;
    width: 5px;
    height: 5px;
    margin: -2.5px 0 0 -2.5px;
    border-radius: 50%;
    background: #bfe0ff;
    opacity: 0;
    animation: zw-spk 760ms cubic-bezier(0.15, 0.7, 0.3, 1) 560ms both;
  }
  .s1 {
    --r: -40deg;
  }
  .s2 {
    --r: 10deg;
    background: #fff;
  }
  .s3 {
    --r: 55deg;
  }
  .txt {
    position: relative;
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
  }
  .dt {
    margin-top: 2px;
    font-size: var(--fs-12);
    color: var(--text-2);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  b {
    font-size: var(--fs-16);
    font-weight: 650;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .btns {
    position: relative;
    flex: none;
    display: flex;
    gap: 7px;
  }
  .btn {
    height: 34px;
    font-size: var(--fs-12-5);
    font-weight: 600;
    padding: 0 13px;
    border-radius: 12px;
    color: var(--text);
    background: var(--surface-2);
    box-shadow: inset 0 1px 0 var(--wa-8);
  }
  .btn:hover {
    background: var(--surface-3);
  }
  .btn.ok {
    background: var(--k);
    color: #04182e;
    font-weight: 650;
  }
  .still .water,
  .still .glass {
    transition: none;
  }
  @media (prefers-reduced-motion: no-preference) {
    .wat:not(.still) .glass {
      animation: pop var(--t-slow) var(--spring) backwards;
    }
    .wat:not(.still) .rise {
      animation: zw-fill 900ms var(--spring) 200ms backwards;
    }
    .wat:not(.still) :is(.txt, .btns) {
      animation: slide var(--t-base) var(--ease) 140ms both;
    }
    .wat:not(.still) .frame {
      animation: frame-in var(--t-slow) var(--ease) 80ms both;
    }
    .wat.drank:not(.still) .title {
      animation: slide var(--t-base) var(--ease) both;
    }
  }
  @keyframes zw-drop {
    0% {
      transform: translateY(-10px) scale(0.6);
      opacity: 0;
    }
    25% {
      opacity: 1;
    }
    85% {
      opacity: 1;
    }
    100% {
      transform: translateY(26px) scale(0.9, 1.1);
      opacity: 0;
    }
  }
  @keyframes zw-ripple {
    from {
      transform: scale(0.4);
      opacity: 0.8;
    }
    to {
      transform: scale(1.25);
      opacity: 0;
    }
  }
  @keyframes zw-spk {
    from {
      transform: rotate(var(--r)) translateY(0) scale(0.6);
      opacity: 1;
    }
    to {
      transform: rotate(var(--r)) translateY(-30px) scale(1);
      opacity: 0;
    }
  }
  /* Açılışta su dipten kendi seviyesine bir kez yükselir. */
  @keyframes zw-fill {
    from {
      transform: translateY(100%);
    }
  }
</style>
