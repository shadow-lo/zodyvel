<script lang="ts">
  // Kaynak Zody'si: ekran çerçeveli Zody, çerçevesi kaynağın renginde (TILE_COLORS); dış ince çizgi durumu söyler. Durağan;
  // yalnız yeni olay gelince (`bump` değişince) bir kez küçük sıçrama (transform). Boşta animasyon yok.
  // "Tatlı Zody'ler" açıksa kaynağın karakteri gelir; durumu çizgi yerine yüzü ve işareti söyler.
  import Crew from '../../mascot/Crew.svelte';
  import { usePixel } from '../../lib/pixel-look';
  import { data } from '../../lib/store.svelte';
  import { TILE_COLORS, type TileKind, type TileTone } from '../../lib/sources';
  import type { ZodyMood } from '../../lib/types';

  interface Props {
    tile: TileKind;
    tone?: TileTone;
    mood?: ZodyMood;
    size?: number;
    /** Yeni olay anahtarı; değişince tek seferlik sıçrama. */
    bump?: number | null;
    alive?: boolean;
  }
  let { tile, tone = 'calm', mood = 'idle', size = 22, bump = null, alive = false }: Props = $props();

  const px = usePixel();
  const cute = $derived(!!data.settings.appearance.cuteZody && !px?.on);
  const TONE_MOOD: Partial<Record<TileTone, ZodyMood>> = { busy: 'working', attention: 'attention', alert: 'error' };
  const face = $derived(cute && mood === 'idle' ? (TONE_MOOD[tone] ?? mood) : mood);
</script>

<span class="sz {tone}" class:cute style:--s="{size}px">
  {#key bump}
    <span class="body" class:hop={bump !== null}><Crew who={tile} mood={face} body={TILE_COLORS[tile]} {size} {alive} /></span>
  {/key}
</span>

<style>
  .sz {
    --ring: transparent;
    position: relative;
    flex: none;
    width: var(--s);
    height: var(--s);
    border-radius: 28%;
    box-shadow: 0 0 0 1.5px var(--ring);
  }
  .busy {
    --ring: color-mix(in srgb, var(--teal) 70%, transparent);
  }
  .attention {
    --ring: color-mix(in srgb, var(--amber) 80%, transparent);
  }
  .alert {
    --ring: color-mix(in srgb, var(--red) 80%, transparent);
  }
  .cute {
    --ring: transparent;
  }
  .off {
    opacity: 0.55;
  }
  .body {
    display: block;
  }
  .hop {
    animation: hop var(--t-slow) var(--ease) 1;
  }
  @keyframes hop {
    0%,
    100% {
      transform: translateY(0) scale(1);
    }
    35% {
      transform: translateY(-22%) scale(1.06, 0.96);
    }
    65% {
      transform: translateY(0) scale(0.97, 1.03);
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .hop {
      animation: none;
    }
  }
</style>
