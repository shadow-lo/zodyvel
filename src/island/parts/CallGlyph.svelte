<script lang="ts">
  // Arama düğmelerinin çizimi: mikrofon, kulaklık, telefonu kapat, aç. `cut`: üstü çizili (kapalı). Piksel temasında kare
  // harita. Çizginin altındaki pay düğmenin zemini rengindedir (--here): çizgi aynı renkteki çizimin üstünde kaybolmasın.
  import Px from './Px.svelte';

  interface Props {
    name: 'mic' | 'head' | 'hang' | 'answer';
    cut?: boolean;
    size?: number;
    /** Piksel temasındaki boy. */
    px?: number;
  }
  let { name, cut = false, size = 16, px = 22 }: Props = $props();
</script>

<Px {name} {cut} size={px}>
  <svg viewBox="0 0 16 16" width={size} height={size} class:solid={name === 'hang' || name === 'answer'} aria-hidden="true">
    {#if name === 'mic'}
      <rect class="fill" x="5.75" y="1.75" width="4.5" height="7.5" rx="2.25" /><path d="M3.5 7.5a4.5 4.5 0 0 0 9 0M8 12v2.25" />
    {:else if name === 'head'}
      <path d="M2.5 10V8a5.5 5.5 0 0 1 11 0v2" /><rect x="1.75" y="9" width="3" height="5" rx="1.2" /><rect x="11.25" y="9" width="3" height="5" rx="1.2" />
    {:else if name === 'answer'}
      <path d="M4.3 1.9c.5-.3 1.1-.1 1.4.4l1.1 2c.2.5.1 1-.3 1.3l-1 .8a8 8 0 0 0 4.1 4.1l.8-1c.3-.4.8-.5 1.3-.3l2 1.1c.5.3.7.9.4 1.4-.6 1.3-1.7 2.2-3.1 2C6.3 13 3 9.7 2.3 5c-.2-1.4.7-2.5 2-3.1z" />
    {:else}
      <path d="M1 9.6c3.6-4.2 10.4-4.2 14 0l-2 2.5-3-1.2V8.7a8 8 0 0 0-4 0v2.2l-3 1.2z" />
    {/if}
    {#if cut}<path class="gap" d="M2.5 2.5l11 11" /><path d="M2.5 2.5l11 11" />{/if}
  </svg>
</Px>

<style>
  svg {
    display: block;
    flex: none;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.5;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
  .fill,
  .solid {
    fill: currentColor;
    stroke: none;
  }
  .gap {
    stroke: var(--here, var(--island));
    stroke-width: 4;
  }
</style>
