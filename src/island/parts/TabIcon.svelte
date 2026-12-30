<script lang="ts">
  // T2 Sekmeler teması simgeleri: kendi çizimimiz (24 px ızgara, 1,8 çizgi, dolgu yok). Başka bir üründen simge
  // alınmadı. Zody'nin yüzü eski üst çubuktaki Zody simgesiyle aynı çizim.
  // Piksel temasında kare harita (lib/pixel.ts PIXEL_TABS); Şeker renginde her sekme kendi renginde.
  import { PIXEL_TABS } from '../../lib/pixel';
  import { usePixel } from '../../lib/pixel-look';
  import Px from './Px.svelte';

  let { name }: { name: string } = $props();
  const px = usePixel();
  const tab = $derived(PIXEL_TABS[name] ?? { icon: 'point' as const, color: 'currentColor' });
</script>

<Px name={tab.icon} color={px?.tone.colorTabs ? tab.color : undefined}><svg viewBox="0 0 24 24" aria-hidden="true">
  {#if name === 'ai'}
    <rect x="3.5" y="5" width="17" height="14" rx="4.2" /><path class="eye" d="M9.4 10.4v3.2M14.6 10.4v3.2" />
  {:else if name === 'home'}
    <path d="M4.5 11 12 4.8 19.5 11v7.5a1.5 1.5 0 0 1-1.5 1.5H6a1.5 1.5 0 0 1-1.5-1.5Z" /><path class="eye" d="M9.8 13v2.4M14.2 13v2.4" />
  {:else if name === 'battery'}
    <rect x="3" y="7.5" width="15.5" height="9" rx="2.6" /><path d="M21.2 10.8v2.4M6.6 11v2M9.8 11v2" />
  {:else if name === 'music'}
    <path d="M9 17.5V6.2l10-2.2v11.3" /><circle cx="6.5" cy="17.5" r="2.5" /><circle cx="16.5" cy="15.3" r="2.5" />
  {:else if name === 'today'}
    <circle cx="12" cy="12" r="3.8" /><path d="M12 3.5v2M12 18.5v2M3.5 12h2M18.5 12h2M6 6l1.4 1.4M16.6 16.6 18 18M6 18l1.4-1.4M16.6 7.4 18 6" />
  {:else if name === 'todos'}
    <path d="m4.5 7.2 1.8 1.8 3-3.2M4.5 15.7l1.8 1.8 3-3.2M12.5 7.8h7M12.5 16.3h7" />
  {:else if name === 'meters'}
    <path d="M4 16.5a8 8 0 0 1 16 0" /><path d="m12 16.5 4-5" /><circle class="pt" cx="12" cy="16.5" r="1" />
  {:else if name === 'agenda'}
    <rect x="4" y="5.2" width="16" height="14.8" rx="3" /><path d="M4 10h16M8.8 3.5v3.4M15.2 3.5v3.4" />
  {:else if name === 'modes'}
    <path d="M19.5 14.6A7.8 7.8 0 1 1 9.4 4.5a6.2 6.2 0 0 0 10.1 10.1Z" />
  {:else if name === 'mail'}
    <rect x="3.5" y="5.5" width="17" height="13" rx="3" /><path d="m5 8 7 5 7-5" />
  {:else if name === 'github'}
    <circle cx="7" cy="5.8" r="2" /><circle cx="7" cy="18.2" r="2" /><circle cx="17" cy="8" r="2" /><path d="M7 7.8v8.4M17 10c0 3.8-4.6 3.4-8.6 6.6" />
  {:else if name === 'pc'}
    <rect x="3.5" y="4.5" width="17" height="11.5" rx="2.5" /><path d="M9 20h6M12 16v4" />
  {:else if name === 'shelf'}
    <path d="M4 13.2 6.6 6h10.8L20 13.2V18a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2Z" /><path d="M4 13.2h4.3l1.2 2h5l1.2-2H20" />
  {:else if name === 'zody'}
    <path d="M5.5 5h13A2.5 2.5 0 0 1 21 7.5v7a2.5 2.5 0 0 1-2.5 2.5H12l-4.5 3.4V17h-2A2.5 2.5 0 0 1 3 14.5v-7A2.5 2.5 0 0 1 5.5 5Z" /><path d="M8.5 11h.01M12 11h.01M15.5 11h.01" class="eye" />
  {:else if name === 'apps'}
    <path d="M9.2 4h5.6l-.9 5.2 3 2.8H7.1l3-2.8Z" /><path d="M12 12v8" />
  {:else if name === 'search'}
    <circle cx="11" cy="11" r="6" /><path d="m20 20-4.6-4.6" />
  {:else if name === 'settings'}
    <path d="M4 7.5h9.5M18.5 7.5H20M4 16.5h3.5M12.5 16.5H20" /><circle cx="16" cy="7.5" r="2.3" /><circle cx="10" cy="16.5" r="2.3" />
  {:else if name === 'more'}
    <path class="eye" d="M6.5 12h.01M12 12h.01M17.5 12h.01" />
  {:else}
    <circle cx="12" cy="12" r="7" />
  {/if}
</svg></Px>

<style>
  svg {
    width: 18px;
    height: 18px;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.8;
    stroke-linecap: round;
    stroke-linejoin: round;
    display: block;
  }
  .eye {
    stroke-width: 2.4;
  }
  .pt {
    fill: currentColor;
    stroke: none;
  }
</style>
