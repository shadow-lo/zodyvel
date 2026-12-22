<script lang="ts">
  // Kokpit uyanışı (K5, design/kokpit-karsilama.html §1): ilk açılışta hap bir kez büyür (adanın kendi boy
  // geçişi, greeter WAKE_HI), Zody'nin gözleri kapalıdan açığa geçer (tek seferlik, 400 ms, yalnız scaleY),
  // "Merhaba!" der; sonra hap biraz daha büyür ve "Kurulum için tıkla" ile durur. Kurulum listesi zorla
  // açılmaz, tıklayınca gelir. Boşta hiçbir şey kıpırdamaz; hareket azaltılmışsa doğrudan davet, animasyonsuz.
  import { Mascot } from '../../mascot';

  let { ask, reduce = false, onopen }: { ask: boolean; reduce?: boolean; onopen: () => void } = $props();
</script>

<button class="wake" class:still={reduce} onclick={onopen} title="Kurulumu aç">
  <span class="eyes once"><Mascot mood={ask ? 'idle' : 'done'} size={28} bare eyeColor={ask ? 'var(--text)' : 'var(--st-done)'} /></span>
  {#key ask}
    <span class="line once" class:ask>{#if ask}Kurulum için tıkla <small>· 1 dakika</small>{:else}Merhaba!{/if}</span>
  {/key}
</button>

<style>
  .wake {
    width: 100%;
    height: 100%;
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 0 16px 0 12px;
    border-radius: 0 0 20px 20px;
  }
  .eyes {
    display: grid;
    flex: none;
  }
  .line {
    font-size: var(--fs-12-5);
    font-weight: 650;
    color: var(--text);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .line.ask {
    font-weight: 550;
    color: var(--text-2);
  }
  .line small {
    font-size: inherit;
    color: var(--text-3);
  }
  @media (prefers-reduced-motion: no-preference) {
    /* Gözler bir kez kapalıdan açılır; yazı ardından belirir. Davete geçişte yalnız yazı yenilenir. */
    .wake:not(.still) .eyes {
      animation: z-open 400ms var(--ease) 140ms both;
    }
    .wake:not(.still) .line {
      animation: fade var(--t-base) var(--ease) 420ms both;
    }
    .wake:not(.still) .line.ask {
      animation-delay: 120ms;
    }
  }
  @keyframes fade {
    from {
      opacity: 0;
      transform: translateX(-4px);
    }
  }
</style>
