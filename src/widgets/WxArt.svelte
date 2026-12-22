<script lang="ts">
  // Hava çizimi (güneş, ay, bulut, yağış): hava widget'ı ve Dock ortak kullanır. Hareket etmez.
  import { wxKind } from '../dock/flyout/widgets';

  let { code, isDay }: { code: number; isDay: boolean } = $props();
  const kind = $derived(wxKind(code, isDay));
  const night = $derived(!isDay);
  const wet = $derived(['rain', 'snow', 'storm', 'fog'].includes(kind));
  const cloudy = $derived(kind !== 'sun' && kind !== 'moon');
</script>

<svg viewBox="0 0 120 100" aria-hidden="true">
  {#if night}
    <circle cx="66" cy="46" r="40" fill="#fff" opacity="0.28" />
    <circle cx="66" cy="46" r="28" fill="#fff" />
    <circle cx="56" cy="40" r="5" fill="#d5d1f3" /><circle cx="74" cy="52" r="7" fill="#d5d1f3" /><circle cx="72" cy="33" r="3" fill="#d5d1f3" />
  {:else if !wet && kind !== 'cloud'}
    <circle cx="66" cy="46" r="40" fill="#fff" opacity="0.45" />
    <circle cx="66" cy="46" r="27" fill="#ffc533" />
  {/if}
  {#if cloudy}
    <path d="M34 84a17 17 0 0 1-1-34 23 23 0 0 1 44-5 20 20 0 0 1 3 39z" fill="#fff" opacity="0.94" />
  {/if}
  {#if kind === 'rain' || kind === 'storm'}<path d="M42 88l-3 9M57 88l-3 9M72 88l-3 9" stroke="#2f6cc4" stroke-width="4" stroke-linecap="round" />{/if}
  {#if kind === 'snow'}<path d="M42 92v.1M57 96v.1M72 92v.1" stroke="#fff" stroke-width="7" stroke-linecap="round" />{/if}
  {#if kind === 'storm'}<path d="M60 58L48 76h10l-4 14 14-19H58z" fill="#ffb21f" />{/if}
</svg>

<style>
  svg {
    display: block;
    width: 100%;
  }
</style>
