<script lang="ts" generics="T extends string">
  // Resimli seçenekler. `pic` seçeneğin küçük SVG'sinin içini çizer (viewBox 0 0 120 70); renkler: --accent, --pic, --pic-2.
  import type { Snippet } from 'svelte';

  interface Props {
    label: string;
    options: readonly { id: T; name: string }[];
    value: T;
    onpick: (id: T) => void;
    pic: Snippet<[T]>;
    /** Sabit sütun sayısı; verilmezse sığdığı kadar. */
    cols?: number;
    disabled?: boolean;
  }
  let { label, options, value, onpick, pic, cols, disabled = false }: Props = $props();

  // Ok tuşları komşu seçeneğe geçer ve onu seçer.
  function onkeydown(e: KeyboardEvent & { currentTarget: HTMLElement }) {
    const step = { ArrowLeft: -1, ArrowUp: -1, ArrowRight: 1, ArrowDown: 1 }[e.key];
    if (!step || disabled) return;
    e.preventDefault();
    const all = [...e.currentTarget.querySelectorAll<HTMLButtonElement>('button')];
    const at = (all.indexOf(document.activeElement as HTMLButtonElement) + step + all.length) % all.length;
    all[at]?.focus();
    onpick(options[at]!.id);
  }
</script>

<span class="looks" style:--cols={cols} class:fixed={!!cols} role="radiogroup" tabindex="-1" aria-label={label} {onkeydown}>
  {#each options as o (o.id)}
    <button type="button" role="radio" aria-checked={value === o.id} class:on={value === o.id} {disabled} onclick={() => onpick(o.id)}>
      <svg viewBox="0 0 120 70" aria-hidden="true">{@render pic(o.id)}</svg>{o.name}
    </button>
  {/each}
</span>

<style>
  .looks {
    --pic: #1b1c25;
    --pic-2: #454959;
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(104px, 1fr));
    gap: 10px;
    width: 100%;
  }
  .fixed {
    grid-template-columns: repeat(var(--cols), 1fr);
  }
  button {
    min-width: 0;
    padding: 9px 9px 8px;
    border-radius: 12px;
    background: var(--surface-2);
    text-align: center;
    font-weight: 600;
    font-size: var(--fs-13);
    overflow-wrap: anywhere;
  }
  button:hover:not(:disabled) {
    background: var(--surface-3);
  }
  .on {
    box-shadow: inset 0 0 0 2px var(--accent);
  }
  svg {
    display: block;
    width: 100%;
    height: 70px;
    margin-bottom: 7px;
    border-radius: 7px;
    background: #0b0c11;
  }
</style>
