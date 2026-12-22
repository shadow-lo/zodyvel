<script lang="ts">
  // Hava durumu widget'ı: arkada önümüzdeki 12 saatin sıcaklık eğrisi ve yağışın geleceği saat, üstünde şimdi; büyük
  // kartta günler. Open-Meteo, şehir elle seçilir; veri `widgets_weather` ile gelir, Rust en çok 30 dakikada bir dışarı
  // çıkar. Animasyon yok. Renkler colors.css'te (gündüz, gece, yağışlı).
  import WxIcon from '../../dock/flyout/WxIcon.svelte';
  import { wxKind } from '../../dock/flyout/widgets';
  import { skyOf, weatherTone, weatherWidget } from '../extra';
  import Frame from '../Frame.svelte';
  import Hero from '../Hero.svelte';
  import { wd } from '../data.svelte';

  const view = $derived(weatherWidget(wd.weather));
  const sky = $derived(wd.weather && skyOf(wd.weather));
  const kind = $derived(wd.weather ? wxKind(wd.weather.code, wd.weather.isDay) : 'cloud');
  /** Güneş ve ay yalnız gökyüzü görünürken. */
  const disc = $derived(kind === 'sun' || kind === 'part-day' ? 'sun' : kind === 'moon' || kind === 'part-night' ? 'moon' : '');
</script>

<Frame id="weather" bare tone="{weatherTone(wd.weather)} {view ? 'scene' : ''}">
  {#if !wd.weatherCity}
    <Hero full mood="sleep" title="Şehir seçilmedi" text="Ayarlar › Modüller › Hava durumu'ndan yaz." />
  {:else if !view || !sky}
    <Hero full mood={wd.weatherMissed ? 'error' : 'idle'} title={wd.weatherMissed ? 'Hava alınamadı' : 'Yükleniyor…'} text={wd.weatherMissed ? 'Birazdan yeniden denenecek.' : ''} />
  {:else}
    <div class="sky">
      <div class="art" aria-hidden="true">
        {#if disc}<i class="disc {disc}"></i>{/if}
        {#if kind !== 'sun' && kind !== 'moon'}<svg class="cloud" viewBox="0 0 60 36"><path d="M15 34a12 12 0 0 1-.5-24A17 17 0 0 1 46 9.500 12.500 12.500 0 0 1 46 34z" /></svg>{/if}
        <div class="view">
          <svg class="land" viewBox="0 0 100 100" preserveAspectRatio="none"><path class="fill" d="{sky.line}V200H0z" /><path class="line" d={sky.line} /></svg>
          {#each sky.rain as x (x)}<i class="drop" style:left="{x}%"></i>{/each}
          {#if view.hours.length}<i class="here" style:top="{sky.now}%"></i>{/if}
        </div>
      </div>
      <div class="now">
        <div class="num" class:wide-num={view.temp.length > 3}>{view.temp}</div>
        <span class="wide long"><b class="cut">{view.label}</b><small class="cut"><span class="range">{view.high} / {view.low}</span><span class="fall">{view.rain || `${view.high} / ${view.low}`}</span></small></span>
      </div>
      <div class="foot"><b class="cut">{view.rain || view.label}</b><small class="cut">{view.note ? 'Son bilinen değer' : `${view.high} / ${view.low}`}</small></div>
      {#if view.hours.length}
        <div class="hours wide">
          {#each view.hours as h (h.label)}<div><b>{h.temp}</b><small>{h.label}</small></div>{/each}
        </div>
      {:else}
        <small class="hours wide cut">{view.note ? `${view.city}, son bilinen değer` : view.city}</small>
      {/if}
    </div>
    <div class="days tall">
      {#each view.days as d (d.day)}
        <div><span class="day">{d.day}</span><WxIcon kind={wxKind(d.code, true)} size={20} /><span class="deg">{d.min}</span><span class="bar"><i style:left="{d.from}%" style:right="{100 - d.to}%"></i></span><b class="deg">{d.max}</b></div>
      {/each}
    </div>
  {/if}
</Frame>

<style>
  :global(.widget.weather.scene) {
    padding: 0;
    gap: 0;
  }
  .sky {
    position: relative;
    flex: 1 1 0;
    min-height: 0;
    display: flex;
    flex-direction: column;
    justify-content: space-between;
    padding: 14px 16px 13px;
  }
  .sky > :not(.art) {
    position: relative;
  }
  .art,
  .view,
  .land {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
  }
  .land {
    overflow: visible;
  }
  .land .fill {
    fill: var(--w-land);
  }
  .land .line {
    fill: none;
    stroke: var(--w-fg);
    stroke-width: 2.5;
    vector-effect: non-scaling-stroke;
  }
  .disc {
    position: absolute;
    right: 17%;
    top: 10%;
    width: min(26cqh, 46px);
    aspect-ratio: 1;
    border-radius: 50%;
    background: var(--w-sun);
  }
  .moon {
    background: var(--w-moon);
  }
  .cloud {
    position: absolute;
    right: 12%;
    top: calc(10% + min(11cqh, 20px));
    width: min(32cqh, 56px);
    fill: var(--w-cloud);
  }
  /* Yağışın geleceği saatler: eğrinin üstünde eğik çizgiler. */
  .drop {
    position: absolute;
    top: 42%;
    width: 2px;
    height: 11px;
    border-radius: 1px;
    background: var(--w-rain);
    transform: rotate(20deg);
  }
  .drop:nth-of-type(even) {
    top: 47%;
  }
  .here {
    position: absolute;
    left: 8%;
    width: 10px;
    height: 10px;
    margin: -5px 0 0 -5px;
    border-radius: 50%;
    background: var(--w-fg);
  }
  .now {
    display: flex;
    align-items: flex-start;
    gap: 12px;
  }
  .now .num {
    font-size: 50px;
  }
  .now span {
    min-width: 0;
  }
  .now > span {
    padding-top: 3px;
    max-width: 52%;
  }
  .now b {
    display: block;
  }
  .foot b {
    display: block;
  }
  .hours {
    display: flex;
    justify-content: space-between;
    font-variant-numeric: tabular-nums;
  }
  .hours div {
    width: 40px;
    margin: 0 -7px;
    text-align: center;
  }
  .days {
    position: relative;
    background: var(--w-ground);
    padding: 12px 16px 14px;
    display: grid;
    gap: 9px;
    font-variant-numeric: tabular-nums;
  }
  .days div {
    display: flex;
    align-items: center;
    gap: 10px;
  }
  .day {
    width: 46px;
  }
  .deg {
    width: 28px;
    text-align: right;
  }
  .bar {
    position: relative;
    flex: 1;
    height: 6px;
    border-radius: 3px;
    background: var(--w-fill);
  }
  .bar i {
    position: absolute;
    top: 0;
    bottom: 0;
    min-width: 6px;
    border-radius: 3px;
    background: linear-gradient(90deg, var(--w-rain), var(--w-sun));
  }
  .fall {
    display: none;
  }
  @container w (max-width: 259px) {
    .now .num {
      font-size: 44px;
    }
    .now .wide-num {
      font-size: 34px;
    }
    .now > span {
      display: none;
    }
  }
  @container w (min-width: 260px) {
    .foot {
      display: none;
    }
  }
  /* Alçak kart: eğri yukarı çıkar, alttaki yazının üstüne binmez. */
  @container w (max-height: 150px) {
    .view {
      height: 76%;
    }
  }
  @container w (max-height: 135px) {
    .now .num {
      font-size: 34px;
    }
    .now .wide-num {
      font-size: 28px;
    }
    .hours b {
      display: none;
    }
  }
  @container w (min-height: 250px) and (min-width: 260px) {
    .now .num {
      font-size: 66px;
    }
    .now > span {
      padding-top: 6px;
    }
    .now b {
      font-size: 16px;
    }
    .now small {
      font-size: 13px;
    }
    .range {
      display: none;
    }
    .fall {
      display: inline;
    }
    .disc {
      width: 58px;
    }
    .cloud {
      width: 70px;
      top: calc(10% + 26px);
    }
  }
  /* Dar uzun: günler iki satıra sığar, çubuk yok. */
  @container w (max-width: 259px) and (min-height: 250px) {
    .bar {
      visibility: hidden;
      width: 0;
    }
    .days {
      padding-inline: 12px;
    }
    .days div {
      gap: 6px;
    }
  }
</style>
