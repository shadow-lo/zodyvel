<script lang="ts">
  // İşlemci, ekran kartı ve belleğin simgesi: rayda ve gösterge widget'larında halkanın ortası.
  let { id, size = 21 }: { id: string; size?: number } = $props();
</script>

<svg width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
  {#if id === 'cpu'}
    <rect x="6" y="6" width="12" height="12" rx="2.5" /><rect x="10" y="10" width="4" height="4" rx="1" />
    <path d="M9.5 6V3M14.5 6V3M9.5 21v-3M14.5 21v-3M6 9.5H3M6 14.5H3M21 9.5h-3M21 14.5h-3" />
  {:else if id === 'gpu'}
    <path d="M3 5v14" /><rect x="3" y="7" width="18" height="10" rx="2.2" /><circle cx="12.5" cy="12" r="2.8" /><path d="M7 17v2.5M11 17v2.5" />
  {:else}
    <rect x="3" y="7.5" width="18" height="8" rx="1.8" />
    <path d="M7.5 10.5v2M12 10.5v2M16.5 10.5v2M6 15.5v2.5M10 15.5v2.5M14 15.5v2.5M18 15.5v2.5" />
  {/if}
</svg>
