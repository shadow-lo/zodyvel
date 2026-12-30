<script lang="ts">
  // Noktanın üstüne gelince: hangi uygulama, ne kullanıyor, ne zamandır. Yalnız bilgi; fareyi tutmaz.
  import { CARD_W, cardHeight, MAX_ROWS, usedFor, type PrivacyUse } from '../../lib/privacy';
  import { data } from '../../lib/store.svelte';

  let { uses }: { uses: readonly PrivacyUse[] } = $props();
  const now = $derived(Math.max(data.minute, Date.now()));
  const shown = $derived(uses.slice(0, MAX_ROWS));
  const more = $derived(uses.length - shown.length);
</script>

<div class="pv-card" role="tooltip" style:width="{CARD_W}px" style:height="{cardHeight(uses.length)}px">
  {#each shown as u (`${u.kind}:${u.app}`)}
    {@const time = usedFor(u.since, now)}
    <div class="r">
      <i style:background={u.kind === 'mic' ? 'var(--pv-mic)' : 'var(--pv-cam)'}></i>
      <b>{u.app}</b>
      <span>{#if u.kind === 'mic'}mikrofon{:else}kamera{/if}</span>
      {#if time}<em>{time}</em>{/if}
    </div>
  {/each}
  {#if more > 0}<div class="r more">+{more} uygulama daha</div>{/if}
</div>

<style>
  .pv-card {
    box-sizing: border-box;
    padding: 8px 12px;
    border-radius: 14px;
    background: color-mix(in srgb, #000, #fff 9%);
    box-shadow: 0 0 0 1px var(--wa-8);
    pointer-events: none;
    text-align: left;
    white-space: nowrap;
  }
  .r {
    height: 22px;
    display: flex;
    align-items: center;
    gap: 7px;
    font-size: var(--fs-11-5);
    font-weight: 400;
    color: var(--text-2);
  }
  i {
    width: 6px;
    height: 6px;
    flex: none;
    border-radius: 50%;
  }
  :global(.island[data-tone]) i {
    border-radius: 0;
  }
  b {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    font-weight: 600;
    color: var(--text);
  }
  em {
    margin-left: auto;
    padding-left: 6px;
    font-style: normal;
    font-variant-numeric: tabular-nums;
    color: var(--text-3);
  }
  .more {
    padding-left: 13px;
    color: var(--text-3);
  }
</style>
