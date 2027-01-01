<script lang="ts" generics="T extends string | number | boolean">
  // Birkaç seçenekten biri, yan yana düğmeler.
  interface Props {
    label: string;
    options: readonly { id: T; name: string }[];
    value: T;
    onpick: (id: T) => void;
    disabled?: boolean;
    /** Yalnız bu seçenek seçilemez. */
    locked?: (id: T) => boolean;
  }
  let { label, options, value, onpick, disabled = false, locked }: Props = $props();
</script>

<span class="seg" role="radiogroup" aria-label={label}>
  {#each options as o (o.id)}
    <button type="button" role="radio" aria-checked={value === o.id} class:on={value === o.id} disabled={disabled || locked?.(o.id)} onclick={() => onpick(o.id)}>{o.name}</button>
  {/each}
</span>
