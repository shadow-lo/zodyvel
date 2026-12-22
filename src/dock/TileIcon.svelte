<script lang="ts">
  // Dock widget'larının çizgi simgeleri (karo ve ayar paneli): 24'lük kutu, yuvarlak uç, dolgu yok.
  import type { TileId } from './tiles';

  let { id, size = 18 }: { id: TileId; size?: number } = $props();
  const PATHS: Record<TileId, string> = {
    ai: 'M12 3.5c.7 4.700 3.300 7.300 8 8-4.700.7-7.300 3.300-8 8-.7-4.700-3.300-7.300-8-8 4.700-.7 7.300-3.300 8-8z',
    music: 'M9 18V6l10-2v12M9 18a2.500 2.500 0 1 1-2.500-2.500A2.500 2.500 0 0 1 9 18zM19 16a2.500 2.500 0 1 1-2.500-2.500A2.500 2.500 0 0 1 19 16z',
    weather: 'M7.500 19a4 4 0 0 1-.4-8A5.500 5.500 0 0 1 17.600 11.500 3.800 3.800 0 0 1 17 19z',
    water: 'M12 3.500c3.400 4 5.500 6.900 5.500 9.900a5.500 5.500 0 0 1-11 0c0-3 2.100-5.900 5.500-9.900z',
    system: 'M6 20v-7M12 20V4M18 20V9',
    todos: 'M4 7l1.500 1.500L8 6M4 16l1.500 1.500L8 15M11.500 7.500H20M11.500 16.500H20',
    timer: 'M12 6.500a7 7 0 1 1 0 14 7 7 0 0 1 0-14zM12 10v3.500l2.300 1.500M9.500 3.500h5',
    github: 'M7 8.500v7M7 3.500a2.500 2.500 0 1 1 0 5 2.500 2.500 0 0 1 0-5zM7 15.500a2.500 2.500 0 1 1 0 5 2.500 2.500 0 0 1 0-5zM17 3.500a2.500 2.500 0 1 1 0 5 2.500 2.500 0 0 1 0-5zM17 8.500c0 4-5 3.500-9 5.500',
    calendar: 'M6 5.500h12A1.500 1.500 0 0 1 19.500 7v11a1.500 1.500 0 0 1-1.500 1.500H6A1.500 1.500 0 0 1 4.500 18V7A1.500 1.500 0 0 1 6 5.500zM4.500 10h15M8.500 3.500v4M15.500 3.500v4',
  };
</script>

<svg viewBox="0 0 24 24" width={size} height={size} aria-hidden="true"><path d={PATHS[id]} /></svg>

<style>
  svg {
    display: block;
    flex: none;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.8;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
</style>
