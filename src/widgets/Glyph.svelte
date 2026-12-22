<script lang="ts" module>
  // Widget düğmelerinin dolu simgeleri (yazı tipi karakterleri bazı bilgisayarlarda renkli emoji çiziliyordu).
  const PATHS = {
    play: 'M8.2 4.9c0-.9 1-1.5 1.8-1l10 6.9c.8.6.8 1.8 0 2.4l-10 6.9c-.8.5-1.8-.1-1.8-1z',
    pause: 'M7.5 4h2A1.5 1.5 0 0 1 11 5.5v13A1.5 1.5 0 0 1 9.500 20h-2A1.500 1.500 0 0 1 6 18.500v-13A1.500 1.500 0 0 1 7.500 4zM14.500 4h2A1.500 1.500 0 0 1 18 5.500v13a1.500 1.500 0 0 1-1.500 1.500h-2a1.500 1.500 0 0 1-1.500-1.500v-13A1.500 1.500 0 0 1 14.500 4z',
    prev: 'M11.500 6.300v11.400c0 .8-.9 1.300-1.600.8l-7.500-5.700a1 1 0 0 1 0-1.600l7.500-5.700c.7-.5 1.600 0 1.600.8zM21.500 6.300v11.400c0 .8-.9 1.300-1.600.8l-7.500-5.700a1 1 0 0 1 0-1.600l7.500-5.700c.7-.5 1.600 0 1.600.8z',
    next: 'M12.500 6.300v11.400c0 .8.9 1.300 1.600.8l7.500-5.700a1 1 0 0 0 0-1.600l-7.500-5.700c-.7-.5-1.600 0-1.600.8zM2.500 6.300v11.400c0 .8.9 1.300 1.600.8l7.500-5.700a1 1 0 0 0 0-1.600L4.100 5.500c-.7-.5-1.600 0-1.600.8z',
    note: 'M9 17.500V6.200c0-.7.5-1.300 1.200-1.400l7.500-1.300c.7-.1 1.300.4 1.300 1.100v10.700a3 3 0 1 1-2-2.800V8.300l-6 1v8.200a3 3 0 1 1-2-2.800z',
    reset: 'M12 5a7 7 0 1 1-6.700 9.100 1.200 1.200 0 0 1 2.300-.7A4.600 4.600 0 1 0 8.500 8.900l1.300 1.300c.5.5.1 1.300-.5 1.300H5.200a.9.9 0 0 1-.9-.9V6.500c0-.7.8-1 1.300-.5l1.200 1.200A7 7 0 0 1 12 5z',
  } as const;
  export type GlyphName = keyof typeof PATHS;
</script>

<script lang="ts">
  let { name, size = 16 }: { name: GlyphName; size?: number } = $props();
</script>

<svg viewBox="0 0 24 24" style:width="{size}px" style:height="{size}px" aria-hidden="true"><path d={PATHS[name]} /></svg>

<style>
  svg {
    display: block;
    fill: currentColor;
    flex: none;
  }
</style>
