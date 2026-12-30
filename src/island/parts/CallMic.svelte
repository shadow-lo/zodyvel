<script lang="ts">
  // Aramanın mikrofonu. Hapta küçük (kapalıysa arkası kırmızı), kartta geniş ve durumu yazılı. Kesin olmayan durum
  // zeminsiz ve çerçevelidir. Renk tek başına anlam taşımaz: çizim, yazı ve ipucu da söyler.
  import type { MicView } from '../../lib/calls';
  import CallGlyph from './CallGlyph.svelte';

  interface Props {
    view: MicView;
    /** Karttaki geniş, yazılı düğme. */
    wide?: boolean;
    disabled?: boolean;
    /** Basılamıyorsa sebebi. */
    why?: string;
    onpress: () => void;
  }
  let { view, wide = false, disabled = false, why = '', onpress }: Props = $props();
  const text = $derived(
    view.mic === null
      ? 'Mikrofon bilinmiyor'
      : view.sure
        ? view.mic === 'on' ? 'Mikrofon açık' : 'Mikrofon kapalı'
        : view.mic === 'on' ? 'Açık olabilir' : 'Kapalı olabilir',
  );
  const label = $derived(
    why ||
      (view.mic === null
        ? 'Mikrofonun durumu bilinmiyor. Değiştirmek için bas.'
        : view.sure
          ? view.mic === 'on' ? 'Mikrofon açık. Kapatmak için bas.' : 'Mikrofon kapalı. Açmak için bas.'
          : view.mic === 'on' ? 'Mikrofon açık olabilir. Kapatmak için bas.' : 'Mikrofon kapalı olabilir. Açmak için bas.'),
  );
</script>

<button class="call-b mic {view.sure ? view.mic : 'guess'}" class:wide {disabled} title={label} aria-label={label} onclick={onpress}>
  <CallGlyph name="mic" cut={view.mic === 'off'} size={wide ? 16 : 14} px={wide ? 22 : 16.5} />
  {#if wide}<span>{text}</span>{:else if view.mic === null}<i aria-hidden="true">?</i>{/if}
</button>

<style>
  .mic {
    position: relative;
    flex: none;
    width: 24px;
    height: 19px;
    display: flex;
    align-items: center;
    justify-content: center;
    border-radius: 7px;
  }
  /* Haptaki küçük düğmenin basılan yeri hapın boyu kadardır. */
  .mic:not(.wide)::after {
    content: '';
    position: absolute;
    inset: -4px 0;
  }
  .on {
    color: var(--green);
  }
  .off {
    --here: var(--red);
    background: var(--red);
    color: var(--on-red);
  }
  .guess {
    color: var(--text-2);
    box-shadow: inset 0 0 0 1px var(--text-3);
  }
  .mic:not(.wide):hover:not(:disabled) {
    background: var(--wa-9);
  }
  .off:not(.wide):hover:not(:disabled) {
    background: color-mix(in srgb, var(--red), #fff 14%);
  }
  .wide {
    flex: 1;
    min-width: 0;
    width: auto;
    height: 100%;
    padding: 0 10px;
    gap: 7px;
    border-radius: 11px;
  }
  .wide.on {
    background: color-mix(in srgb, var(--green) 15%, transparent);
  }
  .wide.on:hover:not(:disabled) {
    background: color-mix(in srgb, var(--green) 24%, transparent);
  }
  .wide.off {
    --here: color-mix(in srgb, var(--call-card), var(--red) 20%);
    background: var(--here);
    color: var(--red);
  }
  .wide.off:hover:not(:disabled) {
    --here: color-mix(in srgb, var(--call-card), var(--red) 30%);
  }
  .wide.guess {
    --here: var(--call-card);
  }
  .wide.guess:hover:not(:disabled) {
    background: var(--wa-9);
  }
  span {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-size: 13px;
    font-weight: 600;
    color: var(--text);
  }
  i {
    margin-left: -1px;
    font: 700 10px/1 var(--font, inherit);
    color: var(--text);
  }
  :global(.call-side.sq) .mic {
    border-radius: 0;
  }
</style>
