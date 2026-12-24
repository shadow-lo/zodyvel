<script lang="ts">
  // Oynatıcı düğmelerinin ve boş kapağın simgesi: Piksel temasında kare harita, diğerlerinde masaüstü widget'larındaki çizim.
  import Px from '../island/parts/Px.svelte';
  import Glyph, { type GlyphName } from '../widgets/Glyph.svelte';

  let { name, size = 16 }: { name: Exclude<GlyphName, 'reset'>; size?: number } = $props();
</script>

<Px name={name === 'note' ? 'music' : name} size={name === 'note' ? (size < 18 ? 11 : 22) : 14}><Glyph {name} {size} /></Px>
