<script lang="ts">
  import { wd } from '../../../widgets/data-core.svelte';
  import { weatherWidget } from '../../../widgets/extra';
  import { WX_PIXELS } from '../../../start/pixel-start';
  import { warmthPath } from '../../tile-view';
  import Pix from '../Pix.svelte';
  import WxIcon from '../WxIcon.svelte';
  import { deg, hourIsDay, nextHours, wxKind, type WxKind } from '../widgets';
  import Num from './Num.svelte';

  let { cards }: { cards: boolean } = $props();
  const w = $derived(weatherWidget(wd.weather));
  const city = $derived(w?.city.split(',')[0] ?? '');
  const kind = $derived(wd.weather ? wxKind(wd.weather.code, wd.weather.isDay) : 'cloud');
  const hours = $derived(nextHours(wd.weather?.hourly ?? [], 5));
  const warmth = $derived(warmthPath(wd.weather, 300, 100));
  const rain = $derived(wd.weather?.rain ?? null);
</script>

{#snippet icon(kind: WxKind, size: number)}<Pix name={WX_PIXELS[kind]} box={size}><WxIcon {kind} {size} /></Pix>{/snippet}
{#snippet facts()}{#if w}<small class="wrap dots"><span>{w.detail}</span>{#if rain !== null}<span>Yağış %{Math.round(rain)}</span>{/if}</small>{#if w.note}<small class="wrap">{w.note}</small>{/if}{/if}{/snippet}
{#snippet hourly()}
  {#each hours as h (h.time)}
    <div class="hcol"><small>{h.label}</small>{@render icon(wxKind(h.code, hourIsDay(h.time)), 20)}<b class="tnum">{deg(h.temp)}</b></div>
  {/each}
{/snippet}
{#snippet daily()}
  {#each w?.days ?? [] as d (d.day)}
    <div class="hcol"><small>{d.day}</small>{@render icon(wxKind(d.code, true), 22)}<b class="tnum">{d.max}</b><small class="tnum">{d.min}</small></div>
  {/each}
{/snippet}

{#if !w}
  <div class={cards ? 'card' : 'hero'}><b>Hava</b><br /><small>{wd.weatherMissed ? 'Okunamadı' : 'Yükleniyor'}</small></div>
{:else if cards}
  <div class="card">
    <div class="rowx">
      {@render icon(kind, 40)}
      <span class="grow"><Num text={w.temp} dot={5} /><small>{city}, {w.label}</small></span>
      <span class="grow tnum side"><b>{w.high}</b><small>{w.low}</small></span>
    </div>
    <div class="facts">{@render facts()}</div>
  </div>
  {#if hours.length}<div class="card cols">{@render hourly()}</div>{/if}
  {#if w.days.length}<div class="card cols">{@render daily()}</div>{/if}
{:else}
  <div class="hero">
    {#if warmth}<svg class="bgx" viewBox="0 0 300 100" preserveAspectRatio="none" aria-hidden="true"><path class="warmth" d={warmth} /></svg>{/if}
    <div class="rowx top">
      <div class="grow"><Num text={w.temp} dot={9} big /><b class="gap8">{w.label}</b><small>{city} · {w.today}</small></div>
      {@render icon(kind, 58)}
    </div>
    {#if hours.length}<div class="cols gap16">{@render hourly()}</div>{/if}
  </div>
  <div class="pad">
    {@render facts()}
    {#if w.days.length}<div class="cols gap12">{@render daily()}</div>{/if}
  </div>
{/if}
