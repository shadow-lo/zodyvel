<script lang="ts">
  // Açık adada üst çubuğun noktası (TabsBar, IconBar): 8 px; üstüne gelince kart altında açılır.
  import { privacyTone, privacyUses } from '../../lib/privacy.svelte';
  import PrivacyCard from './PrivacyCard.svelte';
  import PrivacyDot from './PrivacyDot.svelte';

  const tone = $derived(privacyTone());
  let open = $state(false);
</script>

{#if tone}
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <span class="pv" onmouseenter={() => (open = true)} onmouseleave={() => (open = false)}>
    <PrivacyDot {tone} size={8} />
    {#if open}<span class="pop"><PrivacyCard uses={privacyUses()} /></span>{/if}
  </span>
{/if}

<style>
  .pv {
    position: relative;
    flex: none;
    width: 20px;
    height: 28px;
    display: grid;
    place-items: center;
  }
  .pop {
    position: absolute;
    z-index: 5;
    top: 30px;
    right: -40px;
    pointer-events: none;
  }
</style>
