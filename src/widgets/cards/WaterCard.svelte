<script lang="ts">
  // Su widget'ı, "saatli bardak": kart (büyük boyda çizilen bardak) içtikçe dolar, kenarında su saatleri yazar; çizgi şu
  // an nerede olman gerektiğidir. Yalnız transform; çizgi dakikada bir yer değiştirir, kayma animasyonu yoktur.
  // Sayı Rust water.rs'te durur; adadaki "İçtim" ve Dock karosuyla aynı sayaç (`water://changed`).
  import { waterFill } from '../../lib/home';
  import { waterHint, waterPace, waterScale, waterWord, weekNames } from '../../lib/water';
  import Frame from '../Frame.svelte';
  import Hero from '../Hero.svelte';
  import { drink, wd } from '../data.svelte';

  const now = $derived(new Date(wd.now));
  const level = $derived(wd.waterOn ? waterFill(wd.glasses, wd.waterGoal) : 0);
  const pace = $derived(waterPace(now, wd.waterFrom, wd.waterTo));
  const marked = $derived(wd.waterOn && level < 1);
  const scale = $derived(waterScale(wd.waterFrom, wd.waterTo));
  const names = $derived(weekNames(now));
  const week = $derived([...wd.waterWeek, wd.glasses].map((n, i) => ({ name: names[i], n, fill: waterFill(n, wd.waterGoal) })));
  const word = $derived(waterWord(now, wd.glasses, wd.waterGoal, wd.waterFrom, wd.waterTo));
  const hint = $derived(waterHint(now, wd.glasses, wd.waterGoal, wd.waterFrom, wd.waterTo));
</script>

{#snippet fill()}
  <div class="level" style:transform={level > 0 ? `translateY(${100 - level * 100}%)` : 'translateY(calc(100% + 12px))'} aria-hidden="true">
    <svg viewBox="0 0 400 24" preserveAspectRatio="none"><path d="M0 14C60 0 120 0 200 12S340 24 400 10V24H0z" /></svg>
  </div>
  {#if marked}<i class="mark" style:transform="translateY({(1 - pace) * 100}%)" aria-hidden="true"></i>{/if}
{/snippet}
{#snippet hours()}
  <div class="scale" aria-hidden="true">{#each scale as s (s.hour)}<span style:bottom="{s.at * 100}%">{s.hour}</span>{/each}</div>
{/snippet}
{#snippet water()}
  <div class="bleed">{@render fill()}{#if wd.waterOn}{@render hours()}{/if}</div>
{/snippet}

<Frame id="water" back={water}>
  {#if !wd.waterOn}
    <Hero full mood="sleep" title="Su ve mola kapalı" text="Ayarlar › Modüller'den aç." />
  {:else}
    <div class="body">
      <div class="tank"><div class="glass">{@render fill()}</div>{@render hours()}</div>
      <div class="sum">
        <div class="num">{wd.glasses}<em>/ {wd.waterGoal}</em></div>
        <small class="word">{word}</small>
        <small class="hint">{hint}</small>
      </div>
      <div class="ft btns">
        <button type="button" class="btn main" onclick={() => drink(1)} aria-label="Bir bardak ekle"><svg class="ln" viewBox="0 0 24 24" aria-hidden="true"><path d="M12 5v14M5 12h14" /></svg>Bardak</button>
        <button type="button" class="btn sq" disabled={wd.glasses === 0} onclick={() => drink(-1)} aria-label="Bir bardak geri al"><svg class="ln" viewBox="0 0 24 24" aria-hidden="true"><path d="M5 12h14" /></svg></button>
      </div>
    </div>
    <div class="week">
      {#each week as d, i (i)}
        <div class:today={i === 6} class:ok={d.fill >= 1} title="{d.n} / {wd.waterGoal} bardak"><span><i style:transform="translateY({(1 - d.fill) * 100}%)"></i></span>{d.name}</div>
      {/each}
    </div>
  {/if}
</Frame>

<style>
  .bleed {
    position: absolute;
    inset: 0;
    pointer-events: none;
  }
  .level,
  .mark {
    position: absolute;
    inset: 0;
  }
  .level {
    background: var(--w-main);
    transition: transform 600ms cubic-bezier(0.2, 0.8, 0.2, 1);
  }
  .bleed .level {
    opacity: var(--w-water);
  }
  .level svg {
    position: absolute;
    bottom: calc(100% - 0.5px);
    width: 100%;
    height: 8px;
    fill: var(--w-main);
  }
  /* Şu an nerede olman gerektiği. Küçük kartta yalnız sağ kenarda kısa bir çizgi: yazının üstünden geçmesin. */
  .mark {
    border-top: 1.5px dashed color-mix(in srgb, var(--w-fg) 65%, transparent);
  }
  .bleed .mark {
    left: auto;
    width: 22px;
    border-top: 2px solid var(--w-fg);
  }
  .scale {
    position: absolute;
    display: none;
    font-size: 10.5px;
    line-height: 1;
    font-variant-numeric: tabular-nums;
    color: var(--w-dim);
  }
  .scale span {
    position: absolute;
    display: flex;
    align-items: center;
    gap: 5px;
    transform: translateY(50%);
  }
  .scale span::before,
  .scale span::after {
    width: 7px;
    height: 1.5px;
    border-radius: 1px;
    background: currentColor;
  }
  .bleed .scale {
    right: 12px;
    top: 0;
    bottom: 0;
    width: 40px;
  }
  .bleed .scale span {
    right: 0;
  }
  .bleed .scale span::after {
    content: '';
  }
  .body {
    display: contents;
  }
  .sum,
  .btns {
    position: relative;
  }
  .num em {
    margin-left: 0.2em;
  }
  .sum small {
    margin-top: 6px;
  }
  .tank,
  .hint,
  .week {
    display: none;
  }
  .ln {
    width: 14px;
    height: 14px;
    fill: none;
    stroke: currentColor;
    stroke-width: 2.4;
    stroke-linecap: round;
  }
  @container w (min-width: 260px) {
    .num {
      font-size: 50px;
    }
    .btn.main {
      flex: 0 1 160px;
    }
  }
  /* Orta boy: saatler kartın sağ kenarında. */
  @container w (min-width: 260px) and (min-height: 136px) {
    .bleed .scale {
      display: block;
    }
    .bleed .mark {
      left: 56%;
      right: 46px;
      width: auto;
      border-top: 1.5px dashed color-mix(in srgb, var(--w-fg) 65%, transparent);
    }
  }
  @container w (max-height: 135px) {
    .sum small {
      display: none;
    }
  }
  /* Büyük boy: çizilen bardak, yanında sayı; altta hafta. */
  @container w (min-width: 260px) and (min-height: 250px) {
    .bleed {
      display: none;
    }
    .body {
      flex: 1 1 0;
      min-height: 0;
      display: grid;
      grid-template: minmax(0, 1fr) auto / minmax(0, 11fr) minmax(0, 12fr);
      column-gap: 16px;
    }
    .tank {
      position: relative;
      display: block;
      grid-row: 1 / 3;
      margin-right: 32px;
    }
    .glass {
      position: absolute;
      inset: 0;
      overflow: hidden;
      border-radius: 16px 16px 34px 34px;
      background: var(--w-fill);
      box-shadow: inset 0 0 0 2px color-mix(in srgb, var(--w-fg) 30%, transparent);
    }
    .tank .scale {
      display: block;
      left: calc(100% + 6px);
      top: 0;
      bottom: 0;
      width: 30px;
    }
    .tank .scale span::before {
      content: '';
    }
    .num {
      font-size: clamp(48px, 17cqw, 84px);
    }
    .sum .word {
      margin-top: 12px;
      font-size: 15px;
      font-weight: 650;
      line-height: 1.3;
      color: var(--w-fg);
    }
    .hint {
      display: block;
    }
    .sum .hint {
      margin-top: 4px;
    }
    .btn.main {
      flex: 1;
    }
    .week {
      display: flex;
      justify-content: space-between;
    }
  }
  .week div {
    display: grid;
    justify-items: center;
    gap: 4px;
    font-size: 11px;
    color: var(--w-dim);
  }
  .week .today {
    color: var(--w-fg);
    font-weight: 650;
  }
  .week span {
    position: relative;
    width: 26px;
    height: 34px;
    overflow: hidden;
    border-radius: 4px 4px 9px 9px;
    background: var(--w-fill);
  }
  .week i {
    position: absolute;
    inset: 0;
    background: var(--w-main);
    opacity: 0.5;
    transition: transform 600ms cubic-bezier(0.2, 0.8, 0.2, 1);
  }
  .week :is(.today, .ok) i {
    opacity: 1;
  }
  :global(:is([data-motion='off'], [data-motion='less'])) :is(.level, .week i) {
    transition: none;
  }
</style>
