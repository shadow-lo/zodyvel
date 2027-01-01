<script lang="ts">
  // Sayfanın sonundaki nadir ayarlar: kapalı gelir, arama gerekince kendisi açar (ui.more). İçinde satır yoksa çizilmez.
  import type { Snippet } from 'svelte';
  import Icon from '../Icon.svelte';
  import type { Page } from '../pages';
  import { ui } from '../state.svelte';
  import { provideMore } from './more';

  let { page, children }: { page: Page; children: Snippet } = $props();
  let count = $state(0);
  provideMore(step => (count += step));
  const open = $derived(!!ui.more[page]);
</script>

<section class="group more" hidden={count === 0}>
  <button type="button" class="more-btn" class:open aria-expanded={open} onclick={() => (ui.more[page] = !open)}>
    <span>Diğer ayarlar ({count})</span><Icon name="chev" />
  </button>
  <div class="more-in" hidden={!open}>{@render children()}</div>
</section>
