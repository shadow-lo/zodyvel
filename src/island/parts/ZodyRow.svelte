<script lang="ts">
  // R2 ortak satır (design/zody-tema-v2.html "A · Satır listesi"): Zody alanında bir oturum ya da bir iş. Solda
  // kısa simge, ortada kalın ad ve tek satır ne yaptığı, sağda süre ve kendi küçük Dots'u (lib/dots.ts durumları).
  // Onay sarı, hata kırmızı ince kenar; renk yalnız noktalarda ve kenarda. Üzerine gelince 2 px kayar
  // (transform). Boşta hareket yok: döngü yalnız düşünen/çalışan satırın noktalarında (ZodyDots kuralları).
  // `chip`: İşlerim şeridinin yatay kartı (kesik kenar sürüyor, düz yeşil sonuç hazır).
  import ZodyDots from './ZodyDots.svelte';
  import type { DotState } from '../../lib/dots';
  import type { DotsSlot } from '../../lib/theme';

  interface Props {
    title: string;
    sub: string;
    meta?: string;
    dot: DotState;
    /** Sol simge yazısı ("CC", "Z"); boşsa simge yok. */
    icon?: string;
    zody?: boolean;
    chip?: boolean;
    ready?: boolean;
    hint?: string;
    onclick?: () => void;
  }
  let { title, sub, meta = '', dot, icon = '', zody = false, chip = false, ready = false, hint, onclick }: Props = $props();

  /** Satır Dots'u: tek sıra beş nokta, göz kırpma ve yüz yok. Limitte hepsi söner (oturum takıldı). */
  const SLOT: DotsSlot = { kind: 'pulse', count: 5, rows: 1, blink: false, smile: false };
</script>

<button class="zr" class:chip class:ready data-st={dot} {onclick} title={hint}>
  {#if icon}<span class="ic" class:z={zody}>{icon}</span>{/if}
  <span class="t"><b>{title}</b><span>{sub}</span></span>
  {#if meta}<span class="meta">{meta}</span>{/if}
  <span class="dc"><ZodyDots state={dot} slot={SLOT} limits={dot === 'limit' ? [0] : []} /></span>
</button>

<style>
  .zr {
    flex: none;
    height: 40px;
    margin-bottom: 4px;
    padding: 0 12px 0 10px;
    display: flex;
    align-items: center;
    gap: 10px;
    min-width: 0;
    border-radius: 12px;
    border: 1px solid transparent;
    background: var(--wa-5);
    text-align: left;
    color: var(--text);
    transition:
      transform var(--t-fast) var(--ease),
      background-color var(--t-fast);
    --dot-size: 4px;
    --dot-gap: 3px;
  }
  .zr:hover {
    background: var(--wa-9);
    transform: translateX(2px);
  }
  .zr[data-st='onay'] {
    border-color: color-mix(in srgb, var(--amber) 28%, transparent);
  }
  .zr[data-st='hata'] {
    border-color: color-mix(in srgb, var(--red) 25%, transparent);
  }
  .ic {
    flex: none;
    width: 22px;
    height: 22px;
    border-radius: 6px;
    display: grid;
    place-items: center;
    font-size: 9.5px;
    font-weight: 700;
    letter-spacing: 0.02em;
    background: var(--wa-8);
    color: var(--text-2);
  }
  .ic.z {
    background: color-mix(in srgb, var(--accent) 18%, transparent);
    color: var(--accent);
  }
  .t {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    line-height: 1.25;
  }
  .t b,
  .t span {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .t b {
    font-size: var(--fs-12-5);
    font-weight: 600;
  }
  .t span {
    font-size: var(--fs-11);
    color: var(--text-2);
  }
  .meta {
    flex: none;
    font-size: var(--fs-11);
    font-variant-numeric: tabular-nums;
    color: var(--text-3);
  }
  [data-st='onay'] .meta {
    color: var(--st-approval);
  }
  [data-st='hata'] .meta {
    color: var(--st-error);
  }
  [data-st='bitti'] .meta {
    color: var(--st-done);
  }
  .dc {
    flex: none;
    display: flex;
    justify-content: flex-end;
    width: 34px;
  }
  /* İşlerim kartı: yatay, kesik mor kenar sürüyor; düz yeşil sonuç hazır. */
  .chip {
    flex: 1;
    margin: 0;
    padding: 0 10px;
    gap: 8px;
    background: var(--ka-25);
    border: 1px dashed color-mix(in srgb, var(--accent) 30%, transparent);
  }
  .chip:hover {
    transform: translateY(-1px);
  }
  .chip.ready {
    border-style: solid;
    border-color: color-mix(in srgb, var(--st-done) 35%, transparent);
  }
  .chip.ready .t span {
    color: var(--st-done);
  }
  .chip .dc {
    order: -1;
    width: auto;
  }
</style>
