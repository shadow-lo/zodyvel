<script lang="ts">
  // Peek: maskot şeridin altından kafasını çıkarır. `wave` ise maskot kendi selamını verir (greet), yanında
  // "Selam!" belirir; değilse yalnız görünür. Açılış selamı (Sade B K2, `hello`): Zody'nin gözleri hapın içinde
  // açılır (yalnız scaleY), yanında günün selamı ve varsa en önemli tek bilgi (onay ya da sıradaki plan).
  // Her şey bir kez oynar (transform/opacity), sürekli çizim yok. Tıklayınca mini hemen açılır.
  import { Mascot } from '../../mascot';

  let {
    wave,
    hello = false,
    text = 'Selam!',
    info = null,
    onopen,
  }: { wave: boolean; hello?: boolean; text?: string; info?: string | null; onopen: () => void } = $props();
</script>

<button class="peek" class:wave class:hello onclick={onopen} title="Aç">
  {#if hello}
    <span class="eyes"><Mascot mood="idle" size={28} bare eyeColor="var(--text)" /></span>
    <span class="line"><b>{text}</b>{#if info}<span class="info"> · {info}</span>{/if}</span>
  {:else}
    <span class="head">
      <Mascot who="zody" mood="idle" size={30} alive={wave} greet={wave} />
      {#if wave}
        <svg class="marks" viewBox="0 0 12 12" aria-hidden="true">
          <path d="M3 3.2 Q5.6 2 7.4 3.8 M2.4 6.4 Q6 5 9.4 7.6" />
        </svg>
      {/if}
    </span>
    {#if wave}<b class="hi">{text}</b>{/if}
  {/if}
</button>

<style>
  .peek {
    width: 100%;
    height: 100%;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 8px;
    border-radius: 0 0 20px 20px;
  }
  .peek.hello {
    justify-content: flex-start;
    padding: 0 16px 0 12px;
    gap: 10px;
  }
  .head,
  .eyes {
    position: relative;
    display: grid;
    flex: none;
  }
  .marks {
    position: absolute;
    top: -3px;
    right: -9px;
    width: 12px;
    height: 12px;
    opacity: 0;
  }
  .marks path {
    fill: none;
    stroke: var(--text-2);
    stroke-width: 1.4;
    stroke-linecap: round;
  }
  .hi,
  .line b {
    font-size: var(--fs-12-5);
    font-weight: 650;
    color: var(--text);
    white-space: nowrap;
  }
  .line {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-size: var(--fs-12-5);
  }
  .info {
    color: var(--text-2);
  }
  @media (prefers-reduced-motion: no-preference) {
    /* Şeridin içinden aşağı süzülür, hafif yaylanır. */
    .head {
      animation: rise var(--t-slow) var(--spring) both;
    }
    .marks {
      animation: marks 520ms steps(7) 160ms both;
    }
    .hi {
      animation: slide var(--t-base) var(--ease) 160ms both;
    }
    /* K2 selamı: gözler bir kez açılır, sonra yazı belirir. */
    .eyes {
      animation: z-open 420ms var(--ease) 120ms both;
    }
    .line {
      animation: z-fade var(--t-base) var(--ease) 380ms both;
    }
  }
  @keyframes rise {
    from {
      transform: translateY(-130%);
    }
  }
  @keyframes marks {
    0%,
    100% {
      opacity: 0;
    }
    30%,
    70% {
      opacity: 1;
    }
  }
  @keyframes slide {
    from {
      transform: translateX(-6px);
      opacity: 0;
    }
  }
</style>
