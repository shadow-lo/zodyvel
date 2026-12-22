<script lang="ts">
  // Karşılama › Hava: yalnız parça ekrandayken okunur; ağ sıklığını Rust sınırlar (weather.rs). Zamanlayıcı yok: ekran
  // her açılışta bir kez sorar. Şehir seçilmemişse Ayarlar'a götürür.
  import WxIcon from '../../../dock/flyout/WxIcon.svelte';
  import { deg, wxKind, wxWarm } from '../../../dock/flyout/widgets';
  import { call, inTauri } from '../../../lib/ipc';
  import { data } from '../../../lib/store.svelte';
  import { conditionOf, type WeatherData } from '../../../widgets/extra';

  const DEMO: WeatherData = { city: 'Örnek şehir', temp: 14, feels: 13, code: 2, isDay: true, wind: 9, min: 7, max: 16, rain: 20, days: [], at: Date.now(), stale: false };

  let wx = $state<WeatherData | null>(inTauri ? null : DEMO);
  let asked = $state(!inTauri);
  const city = $derived(data.settings.features.weatherCity);

  $effect(() => {
    if (!inTauri || !city) return;
    let alive = true;
    void call<WeatherData | null>('widgets_weather').then(w => {
      if (!alive) return;
      wx = w ?? null;
      asked = true;
    });
    return () => {
      alive = false;
    };
  });
  const kind = $derived(wx ? wxKind(wx.code, wx.isDay) : 'cloud');
  const openPage = () => void call('open_settings', { page: 'ozellikler' });
</script>

{#if inTauri && !city}
  <button class="wx" onclick={openPage}><span class="ic"><WxIcon kind="part-day" size={26} /></span><span class="c">Şehrini seç</span><span class="s">Ayarlar'dan</span></button>
{:else if wx}
  <div class="wx" title="{wx.city} · en az {deg(wx.min)}, en çok {deg(wx.max)}">
    <span class="top"><span class="ic" class:warm={wxWarm(kind)}><WxIcon {kind} size={26} /></span><span class="deg">{deg(wx.temp)}</span></span>
    <span class="c">{conditionOf(wx.code, wx.isDay).label}</span>
    <span class="s">{wx.stale ? 'Son bilinen' : wx.city.split(',')[0]}</span>
    <span class="r">{deg(wx.min)} / {deg(wx.max)}</span>
  </div>
{:else}
  <div class="wx"><span class="ic"><WxIcon kind="cloud" size={26} /></span><span class="c">{asked ? 'Havaya bakamadım' : 'Bakıyorum'}</span><span class="s">{asked ? 'Sonra denerim' : ''}</span></div>
{/if}

<style>
  .wx {
    height: 100%;
    min-width: 0;
    display: flex;
    flex-direction: column;
    text-align: left;
  }
  .top {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .ic {
    color: var(--text-2);
    display: inline-flex;
  }
  .warm {
    color: var(--warn);
  }
  .deg {
    font-size: 24px;
    font-weight: 650;
    line-height: 1;
    color: var(--text);
    font-variant-numeric: tabular-nums;
  }
  .c {
    margin-top: 7px;
    font-size: 12px;
    font-weight: 600;
    line-height: 1.2;
    color: var(--text);
  }
  .s,
  .r {
    font-size: 10.5px;
    color: var(--text-3);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .s {
    margin-top: 1px;
  }
  .r {
    margin-top: auto;
    font-variant-numeric: tabular-nums;
  }
</style>
