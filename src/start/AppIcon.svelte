<script lang="ts">
  // Uygulama simgesi: görününce istenir (uzun listede görünmeyenin simgesi okunmaz). Gelene kadar baş harfi durur.
  import { needIcon, sd } from './data.svelte';

  let { id, name, size, lazy = false }: { id: string; name: string; size: number; lazy?: boolean } = $props();

  let el = $state<HTMLElement>();
  $effect(() => {
    if (!lazy) return needIcon(id);
    if (!el) return;
    const seen = new IntersectionObserver(list => {
      if (!list.some(e => e.isIntersecting)) return;
      seen.disconnect();
      needIcon(id);
    });
    seen.observe(el);
    return () => seen.disconnect();
  });
  const url = $derived(sd.icons[id]);
</script>

<span class="icon" bind:this={el} style:width="{size}px" style:height="{size}px" style:font-size="{size * 0.42}px" aria-hidden="true">
  {#if url}<img src={url} alt="" draggable="false" />{:else}<i>{[...name][0]?.toLocaleUpperCase('tr') ?? ''}</i>{/if}
</span>

<style>
  .icon {
    flex: none;
    display: block;
  }
  img {
    display: block;
    width: 100%;
    height: 100%;
    object-fit: contain;
  }
  i {
    width: 100%;
    height: 100%;
    border-radius: 26%;
    display: grid;
    place-items: center;
    background: var(--surface-2);
    color: var(--text-2);
    font-style: normal;
    font-weight: 600;
  }
</style>
