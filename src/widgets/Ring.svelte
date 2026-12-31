<script lang="ts">
  // Dolan halka: gri iz, iki yarım maske ve yuvarlak uç; yalnız dönerek dolar (rail/motion.ts `sweep`). Çapı `--d`, kalınlığı
  // `--b`, rengi `--c` ile dışarıdan gelir. Çentikteki ray ve gösterge widget'ları aynısını çizer.
  import type { Snippet } from 'svelte';

  /** `empty`: değer bilinmiyor, yalnız gri iz. `children`: halkanın ortası. */
  let { empty, children }: { empty: boolean; children: Snippet } = $props();
</script>

<span class="o">
  <i class="track"></i>
  <span class="arcs" class:none={empty}>
    <span class="half r"><i data-arc></i></span>
    <span class="half l"><i data-arc></i></span>
    <i class="cap"></i>
    <i class="cap" data-arc></i>
  </span>
  <span class="mid">{@render children()}</span>
</span>

<style>
  .o {
    position: relative;
    display: block;
    width: var(--d);
    height: var(--d);
  }
  .track,
  .half i {
    position: absolute;
    left: 0;
    top: 0;
    box-sizing: border-box;
    width: var(--d);
    height: var(--d);
    border: var(--b) solid rgb(255 255 255 / 0.13);
    border-radius: 50%;
  }
  .none {
    visibility: hidden;
  }
  .half {
    position: absolute;
    top: 0;
    width: calc(var(--d) / 2);
    height: var(--d);
    overflow: hidden;
  }
  .half i {
    border-color: var(--c);
  }
  .half.r {
    left: calc(var(--d) / 2);
  }
  .half.r i {
    left: calc(var(--d) / -2);
    clip-path: inset(0 50% 0 0);
  }
  .half.l {
    left: 0;
  }
  .half.l i {
    clip-path: inset(0 0 0 50%);
  }
  .cap {
    position: absolute;
    inset: 0;
  }
  .cap::before {
    content: '';
    position: absolute;
    left: 50%;
    top: 0;
    width: var(--b);
    height: var(--b);
    margin-left: calc(var(--b) / -2);
    border-radius: 50%;
    background: var(--c);
  }
  .mid {
    position: absolute;
    inset: 0;
    display: grid;
    place-items: center;
  }
</style>
