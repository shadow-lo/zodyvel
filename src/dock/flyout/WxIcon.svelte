<script lang="ts">
  // Hava durumu simgesi (inline SVG, emoji yok). Çizgiler eskizle aynı: 24'lük kutu, yuvarlak uç, dolgu yok.
  import type { WxKind } from './widgets';

  let { kind, size = 18 }: { kind: WxKind; size?: number } = $props();

  const cloud = 'M8 20a3.6 3.6 0 0 1-.3-7.2A5 5 0 0 1 17.3 13 3.6 3.6 0 0 1 17 20z';
  const highCloud = 'M7 15a4 4 0 0 1-.5-7.97A5.5 5.5 0 0 1 17 6.5 4.25 4.25 0 0 1 17 15z';
</script>

<svg viewBox="0 0 24 24" width={size} height={size} aria-hidden="true">
  {#if kind === 'sun'}
    <circle cx="12" cy="12" r="4" /><path d="M12 3v2M12 19v2M3 12h2M19 12h2M5.6 5.6l1.4 1.4M17 17l1.4 1.4M5.6 18.4L7 17M17 7l1.4-1.4" />
  {:else if kind === 'moon'}
    <path d="M19 14.5A7.5 7.5 0 0 1 9.5 5a7.5 7.5 0 1 0 9.5 9.5z" />
  {:else if kind === 'part-day'}
    <circle cx="9" cy="9" r="3.2" /><path d="M9 3v1.2M3 9h1.2M4.8 4.8l.9.9M13.2 4.8l-.9.9" /><path d={cloud} />
  {:else if kind === 'part-night'}
    <path d="M12.5 9.2A4 4 0 0 1 8 4a4 4 0 1 0 4.5 5.2z" /><path d={cloud} />
  {:else if kind === 'cloud'}
    <path d="M7 18a4 4 0 0 1-.5-7.97A5.5 5.5 0 0 1 17 9.5a4.25 4.25 0 0 1 0 8.5z" />
  {:else if kind === 'fog'}
    <path d="M5 8h14M3 12h18M5 16h14M8 20h8" />
  {:else if kind === 'rain'}
    <path d={highCloud} /><path d="M8 18l-1 3M12 18l-1 3M16 18l-1 3" />
  {:else if kind === 'snow'}
    <path d={highCloud} /><path d="M8 18.5v.01M12 18.5v.01M16 18.5v.01M10 21.5v.01M14 21.5v.01" />
  {:else}
    <path d={highCloud} /><path d="M12.5 15l-2 3.2h3L11.5 21.5" />
  {/if}
</svg>

<style>
  svg {
    fill: none;
    stroke: currentColor;
    stroke-width: 1.7;
    stroke-linecap: round;
    stroke-linejoin: round;
    flex: none;
  }
</style>
