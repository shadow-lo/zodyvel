<script lang="ts">
  // Büyük sayı: Piksel'de karelerle, diğerlerinde yazıyla. `tail` yanındaki küçük parça ("/8").
  import { led } from '../../../lib/pixel';
  import { usePixel } from '../../../lib/pixel-look';

  /** `dot`: Piksel'de bir karenin boyu (px). */
  let { text, dot, big = false, tail = '' }: { text: string; dot: number; big?: boolean; tail?: string } = $props();
  const px = usePixel();
  const lit = $derived(led(!!px?.on, text, undefined, true));
</script>

{#if lit.style}
  <span class="ledrow"><span class="led" data-led="" style="{lit.style};--lp:{dot}px">{text}</span>{#if tail}<em>{tail}</em>{/if}</span>
{:else}
  <span class={big ? 'huge' : 'bigs'}>{text}{#if tail}<em>{tail}</em>{/if}</span>
{/if}
