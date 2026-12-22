<script lang="ts">
  // Zody'li durum satırı. `full`: kartın kalan yerini doldurur; boş, yükleniyor, kapalı ve hata durumları hep bununla
  // çizilir. `plain`: Zody'siz, büyük cümle ve altta küçük açıklama (sade kartlar). Zody burada durağandır.
  import type { ZodyMood } from '../lib/types';
  import Zody from '../mascot/Zody.svelte';

  let { mood = 'idle', title, text = '', full = false, plain = false }: { mood?: ZodyMood; title: string; text?: string; full?: boolean; plain?: boolean } = $props();
</script>

{#if plain}
  <div class="plain" role="status"><div class="say">{title}</div>{#if text}<small>{text}</small>{/if}</div>
{:else}
  <div class="hero" class:full role={full ? 'status' : undefined}>
    <span class="face"><Zody {mood} size={56} /></span>
    <span class="tx"><b>{title}</b>{#if text}<small>{text}</small>{/if}</span>
  </div>
{/if}

<style>
  .hero {
    display: flex;
    align-items: center;
    gap: 14px;
  }
  .face {
    flex: none;
  }
  .tx {
    min-width: 0;
  }
  b {
    display: block;
    font-size: 16px;
    font-weight: 650;
    line-height: 1.25;
  }
  small {
    margin-top: 2px;
    text-wrap: pretty;
  }
  .full,
  .plain {
    flex: 1 1 0;
    min-height: 0;
  }
  .plain {
    display: flex;
    flex-direction: column;
    justify-content: space-between;
  }
  @container w (max-width: 259px) {
    b {
      font-size: 13.5px;
    }
    .full {
      flex-direction: column;
      justify-content: center;
      gap: 6px;
      text-align: center;
    }
  }
  @container w (min-height: 250px) {
    .full {
      flex-direction: column;
      justify-content: center;
      gap: 10px;
      text-align: center;
    }
    .full .face {
      zoom: 1.9;
    }
    .full small {
      max-width: 240px;
    }
    .plain .say {
      font-size: 28px;
    }
  }
  @container w (min-height: 250px) and (min-width: 260px) {
    .full b {
      font-size: 18px;
    }
  }
  @container w (max-width: 259px) and (min-height: 250px) {
    .plain .say {
      font-size: 23px;
    }
  }
  /* Çok alçak dar kart: yazı yeter. */
  @container w (max-width: 259px) and (max-height: 160px) {
    .full .face {
      display: none;
    }
    .plain .say {
      font-size: 16px;
    }
  }
</style>
