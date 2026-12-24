<script lang="ts">
  // Hava simgesi: Piksel temasında kare harita, diğerlerinde Dock takvimindeki çizim.
  import WxIcon from '../dock/flyout/WxIcon.svelte';
  import { wxKind } from '../dock/flyout/widgets';
  import Px from '../island/parts/Px.svelte';
  import type { WeatherData } from '../widgets/extra';
  import { WX_PIXELS } from './pixel-start';

  let { at, size }: { at: WeatherData; size: number } = $props();
  const kind = $derived(wxKind(at.code, at.isDay));
</script>

<Px name={WX_PIXELS[kind]} size={22}><WxIcon {kind} {size} /></Px>
