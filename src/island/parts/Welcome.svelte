<script lang="ts">
  // Tanıtım turu, Sade B K2 "tek sahne" (Kullanıcı seçimi 30.11.2026; design/sade-B-ust-cubuk-karsilama.html): ilk
  // açılışta ya da Ayarlar → Ada → "Turu yeniden göster". Mini adanın sahne düzeninde üç adım: solda büyük Zody
  // (adıma göre göz), küçük üst satır, büyük başlık, tek cümle; altta ince 3 parçalı çizgi, "Atla" ve beyaz
  // "İleri". Renk alanı yalnız onay adımında (sarı), çünkü anlatılan şey o renk. Mor düğme yok.
  // Hareket yalnız adım değişince bir kez (opacity/transform); boşta hiçbir şey kıpırdamaz.
  import { Mascot } from '../../mascot';
  import { tourSteps } from '../../lib/peek';
  import { data } from '../../lib/store.svelte';
  import { themeOf } from '../../lib/theme';

  let { onclose }: { onclose: () => void } = $props();

  const steps = $derived(tourSteps(data.settings.shortcuts, themeOf(data.settings.appearance.layout).groups === 'flat'));
  let at = $state(0);
  const current = $derived(steps[at] ?? steps[0]!);
  const last = $derived(at === steps.length - 1);
  const next = () => (last ? onclose() : at++);
</script>

<div class="welcome">
  <div class="field" class:on={current.field === 'approval'} aria-hidden="true"></div>
  <div class="scene">
    <span class="hero" class:first={at === 0}>
      <Mascot
        mood={current.mood}
        size={64}
        alive
        greet={at === 0}
        body="var(--line-strong)"
        eyeColor={current.field === 'approval' ? 'var(--st-approval)' : 'var(--text)'}
      />
    </span>
    {#key at}
      <div class="copy">
        <small class="eyebrow">{current.eyebrow} · {at + 1} / {steps.length}</small>
        <b>{current.title}</b>
        <p>{current.text}</p>
      </div>
    {/key}
  </div>
  <div class="foot">
    <span class="segs" aria-hidden="true">
      {#each steps as _, i (i)}<i class:on={i <= at}></i>{/each}
    </span>
    <span class="sp"></span>
    {#if !last}<button class="ghost" onclick={onclose}>Atla</button>{/if}
    {#if at > 0}<button class="ghost" onclick={() => at--}>Geri</button>{/if}
    <button class="white" onclick={next}>{last ? 'Başlayalım' : 'İleri'}</button>
  </div>
</div>

<style>
  .welcome {
    position: relative;
    width: 100%;
    height: 100%;
    display: flex;
    flex-direction: column;
    padding: 18px 20px 14px 18px;
    overflow: hidden;
  }
  /* Onay adımının renk alanı: önceden çizilmiş degrade, yalnız opacity geçişi. */
  .field {
    position: absolute;
    inset: 0;
    opacity: 0;
    pointer-events: none;
    background: linear-gradient(
      100deg,
      color-mix(in srgb, var(--st-approval) 50%, #000),
      color-mix(in srgb, var(--st-approval) 16%, #000) 40%,
      transparent 72%
    );
    transition: opacity 500ms var(--ease);
  }
  .field.on {
    opacity: 1;
  }
  .scene {
    position: relative;
    flex: 1;
    min-height: 0;
    display: flex;
    align-items: center;
    gap: 18px;
  }
  .hero {
    display: grid;
    flex: none;
    width: 96px;
    place-items: center;
    transform-origin: 50% 85%;
  }
  .copy {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 3px;
  }
  .eyebrow {
    font-size: var(--fs-11);
    color: var(--text-3);
    font-variant-numeric: tabular-nums;
  }
  .copy b {
    font-size: 21px;
    font-weight: 650;
    letter-spacing: -0.01em;
  }
  .copy p {
    margin: 2px 0 0;
    font-size: var(--fs-12-5);
    line-height: 1.45;
    color: var(--text-2);
  }
  .foot {
    position: relative;
    display: flex;
    align-items: center;
    gap: 6px;
  }
  /* İnce 3 parçalı adım çizgisi: geçilen parçalar beyaz. */
  .segs {
    width: 120px;
    display: flex;
    gap: 4px;
  }
  .segs i {
    flex: 1;
    height: 2px;
    border-radius: 2px;
    background: var(--line-strong);
    transition: background var(--t-base) var(--ease);
  }
  .segs i.on {
    background: var(--text);
  }
  .sp {
    flex: 1;
  }
  .foot button {
    height: 28px;
    padding: 0 12px;
    border-radius: 9px;
    font-size: var(--fs-12);
    font-weight: 600;
  }
  .ghost {
    color: var(--text-2);
  }
  .ghost:hover {
    background: var(--wa-6);
    color: var(--text);
  }
  .white {
    background: var(--text);
    color: var(--on-bright);
  }
  .white:hover {
    opacity: 0.9;
  }
  @media (prefers-reduced-motion: no-preference) {
    /* İlk adım: şeridin içinden süzülür. Sonraki adımlarda yalnız yazı kayar; Zody gözleriyle tepki verir. */
    .hero.first {
      animation: rise 560ms var(--spring) both;
    }
    .copy {
      animation: slide var(--t-base) var(--ease) both;
    }
  }
  @keyframes rise {
    from {
      transform: translateY(-150%);
    }
  }
  @keyframes slide {
    from {
      transform: translateX(8px);
      opacity: 0;
    }
  }
</style>
