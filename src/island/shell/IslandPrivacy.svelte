<script lang="ts">
  // Mikrofon ve kamera noktası, hapın ve üst çubuğun olmadığı ekranlarda (bildirim kartı, ses göstergesi, şarj, Uzaktan
  // Kontrol, Bitiş, ara boy, arama, yazma): adanın sağ köşesinde durur. Kart açmaz; adlar ipucunda yazar.
  import { privacyUses } from '../../lib/privacy.svelte';
  import { insetFor } from '../levels';
  import PrivacyDot from '../parts/PrivacyDot.svelte';
  import type { IslandShell } from './shell.svelte';

  let { s }: { s: IslandShell } = $props();
  const size = $derived(s.stage.on ? s.stage.size : s.size);
  const at = $derived(insetFor(size, s.dock));
  /** Alçak kapsülde (ses göstergesi, şarj) dikeyde ortada. */
  const low = $derived(size.h <= 40);
  const title = $derived(privacyUses().map(u => `${u.app}: ${u.kind === 'mic' ? 'Mikrofon' : 'Kamera'}`).join('\n'));
</script>

{#if s.privacyAt === 'corner' && s.privacy && size.w > 0}
  <span class="corner-pv" {title} style:top="{at.t + (low ? size.h / 2 - 8 : 2)}px" style:right="{at.r + (low ? 5 : 2)}px"><PrivacyDot tone={s.privacy} /></span>
{/if}

<style>
  .corner-pv {
    position: absolute;
    z-index: 3;
    width: 16px;
    height: 16px;
    display: grid;
    place-items: center;
  }
</style>
