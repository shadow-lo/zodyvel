<script lang="ts">
  // Adadaki ve Ayarlar'daki maskotun girişi: "Tatlı Zody'ler" açıksa `who` karakteri, kapalıysa bugünkü Zody (Zody.svelte,
  // aynen). Yalnız gözlerin çizildiği yerler (bare) ve Piksel teması her zaman bugünkü Zody'dir. Widget pencereleri ada
  // deposunu yüklemez, orada widgets/Face.svelte kullanılır; Dock ayardan etkilenmez.
  import type { ComponentProps } from 'svelte';
  import { usePixel } from '../lib/pixel-look';
  import { data } from '../lib/store.svelte';
  import Character from './Character.svelte';
  import type { CharacterId } from './characters';
  import Zody from './Zody.svelte';

  type Props = ComponentProps<typeof Zody> & {
    who?: CharacterId;
    /** Sayfanın tek büyük karakteri: kendi kendine de oynar. Aynı anda ekranda tek sahne. */
    stage?: boolean;
  };
  let { who, stage = false, ...rest }: Props = $props();
  const px = usePixel();
</script>

{#if who && !rest.bare && !px?.on && data.settings.appearance.cuteZody}
  <Character id={who} mood={rest.mood} size={rest.size} alive={rest.alive} {stage} interactive={rest.interactive} greet={rest.greet} />
{:else}
  <Zody {...rest} />
{/if}
