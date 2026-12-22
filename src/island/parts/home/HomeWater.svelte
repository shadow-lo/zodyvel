<script lang="ts">
  // Karşılama › Su: küçük saatli bardak (yalnız transform), bugünkü bardak ve ekle/geri al. Çizgi şu an nerede olman
  // gerektiğidir. Sayı Rust water.rs'te.
  import { waterFill } from '../../../lib/home';
  import { call, inTauri, on } from '../../../lib/ipc';
  import { data } from '../../../lib/store.svelte';
  import { dayKey, waterBehind, waterPace, waterWord } from '../../../lib/water';

  let { now }: { now: number } = $props();

  let glasses = $state(inTauri ? 0 : 3);
  let busy = false;
  const f = $derived(data.settings.features);
  const goal = $derived(f.waterGoal);
  const at = $derived(new Date(now));
  const day = $derived(dayKey(at));
  const fill = $derived(waterFill(glasses, goal));
  const pace = $derived(waterPace(at, f.waterFrom, f.waterTo));
  const behind = $derived(waterBehind(at, glasses, goal, f.waterFrom, f.waterTo));

  $effect(() => {
    if (!inTauri) return;
    let alive = true;
    const stop = on<number>('water://changed', n => (glasses = n));
    void call<number>('water_get', { day }).then(n => {
      if (alive && n !== undefined) glasses = n;
    });
    return () => {
      alive = false;
      stop();
    };
  });

  async function log(delta: 1 | -1) {
    if (busy) return;
    if (!inTauri) {
      glasses = Math.max(0, glasses + delta);
      return;
    }
    busy = true;
    const n = await call<number>('water_log', { day, delta });
    busy = false;
    if (n !== undefined) glasses = n;
  }
</script>

<div class="top" title={waterWord(at, glasses, goal, f.waterFrom, f.waterTo)}>
  <span class="glass" aria-hidden="true">
    <i class="lv" style:transform="translateY({(1 - fill) * 100}%)"></i>
    {#if fill < 1}<i class="mark" style:transform="translateY({(1 - pace) * 100}%)"></i>{/if}
  </span>
  <span class="tx"><span class="n">{glasses}<small>/{goal}</small></span><span class="s">{fill >= 1 ? 'Hedef tamam' : behind ? `${behind} geride` : 'bardak su'}</span></span>
</div>
<div class="act">
  <button class="add" onclick={() => log(1)}>+ Bardak</button>
  {#if glasses > 0}<button class="un" aria-label="Bir bardak geri al" title="Geri al" onclick={() => log(-1)}>−</button>{/if}
</div>

<style>
  .top {
    display: flex;
    align-items: center;
    gap: 10px;
  }
  .glass {
    flex: none;
    position: relative;
    width: 40px;
    height: 54px;
    border-radius: 7px 7px 13px 13px;
    overflow: hidden;
    background: var(--surface);
  }
  /* Kenar suyun üstünde kalsın. */
  .glass::after {
    content: '';
    position: absolute;
    inset: 0;
    border-radius: inherit;
    box-shadow: inset 0 0 0 1.5px rgb(255 255 255 / 0.45);
  }
  .glass i {
    position: absolute;
    inset: 0;
  }
  .lv {
    background: #4f9dff;
    transition: transform 520ms var(--spring);
  }
  .mark {
    border-top: 1.5px dashed #fff;
  }
  .tx {
    min-width: 0;
    display: flex;
    flex-direction: column;
  }
  .n {
    font-size: 19px;
    font-weight: 650;
    line-height: 1.1;
    color: var(--text);
    font-variant-numeric: tabular-nums;
  }
  .n small {
    font-size: 12px;
    font-weight: 600;
    color: var(--text-3);
  }
  .s {
    font-size: 10.5px;
    color: var(--text-2);
    white-space: nowrap;
  }
  .act {
    margin-top: auto;
    display: flex;
    gap: 5px;
  }
  .act button {
    height: 26px;
    border-radius: 999px;
    font-size: var(--fs-11);
    font-weight: 650;
    color: var(--text);
    background: var(--surface-2);
    transition: transform var(--t-fast) var(--ease);
  }
  .act button:hover {
    background: var(--surface-3);
  }
  .act button:active {
    transform: scale(0.95);
  }
  .add {
    flex: 1;
    white-space: nowrap;
  }
  .act .un {
    width: 26px;
    color: var(--text-2);
  }
</style>
