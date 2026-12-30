<script lang="ts">
  import { pixelPath } from './icons';
  import type { RingTheme } from './themes';

  /** `look`: bakılan yön (derece); yoksa düz bakar. */
  let { kind, look }: { kind: RingTheme['icons']; look: number | null } = $props();

  // f çerçeve, k ekran, c yanak, m ağız
  const FACE = [
    '..fffffffffffffffff..',
    '.fffffffffffffffffff.',
    ...Array<string>(7).fill('ffkkkkkkkkkkkkkkkkkff'),
    'ffkcckkkkkkkkkkkcckff',
    'ffkcckkkkmmmkkkkcckff',
    'ffkkkkkkkkkkkkkkkkkff',
    'ffkkkkkkkkkkkkkkkkkff',
    '.fffffffffffffffffff.',
    '..fffffffffffffffff..',
  ].join(' ');
  const EYES = '.ee.....ee. eeee...eeee eeee...eeee eeee...eeee .ee.....ee.';
  const LAYERS = [
    ['k', '#0c0e1a'],
    ['f', 'var(--zody, #8fa8ff)'],
    ['c', '#ff8fb0'],
    ['m', '#ffc857'],
  ].map(([ch, fill]) => ({ fill, d: pixelPath(FACE, ch) }));

  const eyes = $derived.by(() => {
    if (look === null) return '';
    const [x, y] = kind === 'pixel' ? [4, 3] : [7, 5];
    const a = (look * Math.PI) / 180;
    return `translate(${(Math.cos(a) * x).toFixed(1)}px, ${(Math.sin(a) * y).toFixed(1)}px)`;
  });
</script>

<div class="zody" aria-hidden="true">
  {#if kind === 'pixel'}
    <svg viewBox="0 0 21 15">{#each LAYERS as l (l.fill)}<path fill={l.fill} d={l.d} />{/each}</svg>
    <svg class="eyes" viewBox="0 0 21 15" style:transform={eyes}><path fill="#ffc857" transform="translate(5 3)" d={pixelPath(EYES, 'e')} /></svg>
  {:else}
    <div class="frame"><div><span class="eyes" style:transform={eyes}><i></i><i></i></span></div></div>
  {/if}
</div>
