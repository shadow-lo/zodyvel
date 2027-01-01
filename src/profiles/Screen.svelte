<script lang="ts" module>
  const EYES = '#cfe4ff';
</script>

<script lang="ts">
  // Profilin küçük ekranı: ada, widget'lar ya da yan çentik, Başlat ve Dock. Durağan çizim; ölçüler kabın genişliğine
  // göre (cqw), kart ve büyük önizleme aynı bileşendir.
  import { drawing, type Look } from './model';

  let { look }: { look: Look } = $props();
  const d = $derived(drawing(look));
</script>

{#snippet zody(size: number, color: string)}
  <svg style:width="{size}cqw" viewBox="0 0 100 78"><rect x="7" y="4" width="86" height="70" rx={d.pixel ? 4 : 15} fill={color} /><rect x="13.5" y="10.5" width="73" height="57" rx={d.pixel ? 2 : 9.5} fill="#040507" /><path d="M36.5 32v11M63.5 32v11" stroke={EYES} stroke-width="11" stroke-linecap={d.pixel ? 'square' : 'round'} /></svg>
{/snippet}
{#snippet squares(n: number, lit = 0)}{#each { length: n } as _, i (i)}<s class:a={i === lit}></s>{/each}{/snippet}
{#snippet lines(widths: number[])}{#each widths as w, i (i)}<u class:a={i === 0} style:width="{w}%"></u>{/each}{/snippet}

<div class="scr" class:px={d.pixel} style:--pa={d.accent} style:--srf={d.surface} style:--dot={d.dots} aria-hidden="true">
  {#if d.widgets === 'desktop'}
    <div class="wd {d.widgetLook}"><div class="z">21:40</div><div class="z">18°</div><div class="z">{@render lines([50, 85, 70])}</div></div>
  {:else if d.widgets === 'notch'}
    <div class="z ct" class:left={d.notchLeft}><i style:--c="#5b9cff"></i><i style:--c="#6fe3cf"></i><i style:--c="#ffc857"></i></div>
  {/if}

  {#if d.start === 'band'}
    <div class="z st band" class:low={!d.dock}><div class="wg"><i></i></div><div class="gr">{@render squares(18)}</div><div class="wg"><i></i></div></div>
  {:else if d.start === 'island'}
    <div class="z st isle"><div class="ar"></div><div class="gr">{@render squares(12)}</div><div class="wg"><i></i><i></i><i></i></div></div>
  {/if}

  <div class="bar" class:px={d.dockPixel} class:compact={d.compact} style:--pa={d.dockAccent} style:--srf={d.dockSurface}>
    {#if d.dock === 'pill'}
      <div class="z dk" style="left:28%;right:28%">{@render zody(3, d.dockAccent)}{@render squares(7)}<b>21:40</b></div>
    {:else if d.dock === 'islands'}
      <div class="z dk" style="left:18%;width:9%">{@render zody(3, d.dockAccent)}{@render squares(1)}</div>
      <div class="z dk" style="left:29%;right:29%">{@render squares(8)}</div>
      <div class="z dk" style="right:18%;width:9%"><b>21:40</b></div>
    {:else if d.dock === 'corners'}
      <div class="z dk" style="left:1.5%;width:12%">{@render zody(3, d.dockAccent)}{@render squares(2)}</div>
      <div class="z dk" style="left:33%;right:33%">{@render squares(7)}</div>
      <div class="z dk" style="right:1.5%;width:12%"><b>21:40</b></div>
    {:else if d.dock === 'bar'}
      <div class="z dk full">{@render zody(3, d.dockAccent)}{@render squares(9)}<b>21:40</b></div>
    {:else}
      <!-- Windows'un kendi görev çubuğu -->
      <div class="wb">{@render squares(7, -1)}</div>
    {/if}
  </div>

  {#if d.island}
    <div class="z isl t-{d.layout}">
      {#if d.layout === 'zody'}
        <div class="mid">{@render zody(9, d.accent)}<u style="width:50%"></u></div>
      {:else if d.layout === 'clock'}
        <div class="mid"><span class="ck">21:40</span><span class="tb">{@render squares(4)}</span></div>
      {:else if d.layout === 'cockpit'}
        <div class="bd"><div class="bx lit">{@render zody(5, '#0006')}</div><div class="bx">{@render lines([60, 90, 75])}</div><div class="bx">{@render lines([40, 80, 90])}</div></div>
      {:else if d.layout === 'sade'}
        <div class="tb">{@render squares(5)}</div>
        <div class="bd"><div class="bx">{@render lines([60, 85, 70])}</div></div>
      {:else if d.layout === 'pixel'}
        <div class="tb">{@render squares(9)}</div>
        <div class="bd"><div class="bx half mid">{@render zody(6, d.accent)}</div><div class="bx">{@render lines([50, 90, 70])}</div></div>
      {:else}
        <div class="tb">{@render squares(8)}</div>
        <div class="bd"><div class="bx half">{@render lines([70, 90, 60])}</div><div class="bx">{@render lines([45, 90, 80, 65])}</div></div>
      {/if}
    </div>
  {/if}
</div>

<style>
  .scr {
    position: relative;
    display: block;
    container-type: inline-size;
    aspect-ratio: 16 / 9;
    overflow: hidden;
    border-radius: 9px;
    background:
      radial-gradient(90% 90% at 78% 108%, #5b6f9c, transparent 70%),
      radial-gradient(80% 90% at 12% 110%, #3d5470, transparent 70%),
      linear-gradient(#1a2335, #2a3850);
    color: #e8e8ec;
    line-height: 1.25;
    text-align: left;
  }
  .scr > * {
    font-size: 1.75cqw;
  }
  .scr :is(div, span, s, u, i) {
    min-width: 0;
  }
  .z {
    position: absolute;
    background: var(--srf);
    box-shadow:
      0 0 0 max(0.1cqw, 0.5px) rgb(255 255 255 / 0.15),
      0 1cqw 3cqw rgb(0 0 0 / 0.35);
  }
  svg {
    flex: none;
    display: block;
  }
  s {
    display: block;
    flex: none;
    width: 2.7cqw;
    height: 2.7cqw;
    border-radius: 0.75cqw;
    background: rgb(255 255 255 / 0.2);
  }
  u {
    display: block;
    height: 0.75cqw;
    margin-top: 0.8cqw;
    border-radius: 1cqw;
    background: rgb(255 255 255 / 0.24);
  }
  s.a,
  u.a {
    background: var(--pa);
  }

  /* Ada */
  .isl {
    top: 0;
    left: 50%;
    width: 42%;
    height: 33%;
    display: flex;
    flex-direction: column;
    gap: 1cqw;
    padding: 1.1cqw 1.3cqw;
    border-radius: 0 0 1.8cqw 1.8cqw;
    transform: translateX(-50%);
  }
  .tb {
    display: flex;
    justify-content: center;
    gap: 1.3cqw;
  }
  .tb s {
    width: 1.6cqw;
    height: 1.6cqw;
    border-radius: 0.5cqw;
  }
  .bd {
    flex: 1;
    display: flex;
    gap: 1cqw;
  }
  .bx {
    flex: 1;
    padding: 1cqw;
    border-radius: 1cqw;
    background: rgb(255 255 255 / 0.08);
  }
  .bx.half {
    flex: 0.5;
  }
  .bx.lit {
    flex: 0.55;
    display: grid;
    place-items: center;
    background: var(--pa);
  }
  .mid {
    flex: 1;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 1cqw;
  }
  .ck {
    font-size: 5.6cqw;
    font-weight: 650;
    line-height: 1;
  }
  .t-sade {
    width: 32%;
    height: 25%;
  }
  .t-sade .tb {
    align-self: center;
    padding: 0.5cqw 1.2cqw;
    border-radius: 2cqw;
    background: rgb(255 255 255 / 0.12);
  }
  .t-sade .bx {
    padding: 0.3cqw 1cqw;
    background: none;
  }
  .t-zody {
    width: 30%;
    height: 27%;
  }
  .t-clock {
    width: 34%;
    height: 25%;
  }

  /* Widget'lar ve yan çentik */
  .wd {
    position: absolute;
    left: 3%;
    top: 7%;
    width: 22%;
    height: 42%;
    display: grid;
    grid-template: 1fr 1fr / 1fr 1fr;
    gap: 1cqw;
  }
  .wd > .z {
    position: relative;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    padding: 1cqw;
    border-radius: 1.4cqw;
    font-size: 2.3cqw;
    font-weight: 650;
  }
  .wd > :last-child {
    grid-column: span 2;
    align-items: stretch;
  }
  .wd.black > .z {
    background: #000;
  }
  .wd.color > :nth-child(1) {
    background: #1f7a5c;
  }
  .wd.color > :nth-child(2) {
    background: #ffd35c;
    color: #3a2a00;
  }
  .wd.color > :nth-child(3) {
    background: #a7d8ff;
  }
  .wd.color u {
    background: #24506f;
  }
  .ct {
    right: 0;
    top: 36%;
    width: 1.7%;
    height: 19%;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: space-evenly;
    border-radius: 1cqw 0 0 1cqw;
  }
  .ct.left {
    left: 0;
    right: auto;
    border-radius: 0 1cqw 1cqw 0;
  }
  .ct i {
    width: 1cqw;
    height: 1cqw;
    border-radius: 50%;
    background: var(--c);
  }

  /* Dock */
  .bar {
    position: absolute;
    inset: 0;
  }
  .dk {
    bottom: 1.6%;
    height: 8.4%;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 1cqw;
    padding: 0 1.2cqw;
    border-radius: 1.5cqw;
  }
  .compact .dk {
    height: 6.6%;
  }
  .compact .dk s {
    width: 2.1cqw;
    height: 2.1cqw;
  }
  .dk.full {
    left: 0;
    right: 0;
    bottom: 0;
    border-radius: 0;
  }
  .dk b {
    font-weight: 600;
    white-space: nowrap;
  }
  .wb {
    position: absolute;
    left: 0;
    right: 0;
    bottom: 0;
    height: 5.6%;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 1cqw;
    background: #1c2433;
  }
  .wb s {
    width: 1.9cqw;
    height: 1.9cqw;
    border-radius: 0.3cqw;
    background: #6c7a92;
  }

  /* Başlat */
  .st {
    display: flex;
    flex-direction: column;
    gap: 1.1cqw;
    padding: 1.4cqw;
  }
  .st.isle {
    left: 34%;
    bottom: 12.5%;
    width: 32%;
    height: 39%;
    border-radius: 1.8cqw;
  }
  .st.band {
    left: 0;
    right: 0;
    bottom: 0;
    height: 45%;
    flex-direction: row;
    align-items: center;
    justify-content: center;
    gap: 3cqw;
    padding-bottom: 5.4cqw;
  }
  .st.band.low {
    padding-bottom: 3.8cqw;
  }
  .ar {
    height: 2.6cqw;
    border-radius: 2cqw;
    background: rgb(255 255 255 / 0.1);
  }
  .gr {
    display: grid;
    grid-template-columns: repeat(6, auto);
    justify-content: space-between;
    gap: 1.3cqw 1cqw;
  }
  .wg {
    flex: 1;
    display: flex;
    gap: 1cqw;
  }
  .wg i {
    flex: 1;
    border-radius: 1cqw;
    background: rgb(255 255 255 / 0.08);
  }
  .band .gr {
    gap: 1.5cqw 2.2cqw;
  }
  .band .wg {
    flex: none;
    width: 17%;
    height: 80%;
  }

  /* Piksel: kareli zemin, köşesiz parçalar. Dock'un teması adadan ayrı olabilir. */
  .scr.px > .z,
  .scr.px .wd .z,
  .bar.px .z {
    border-radius: 0.5cqw;
    background:
      radial-gradient(rgb(var(--dot) / 0.3) 18%, transparent 20%) 0 0 / 0.9cqw 0.9cqw,
      var(--srf);
    box-shadow:
      0 0 0 max(0.15cqw, 0.6px) color-mix(in srgb, var(--pa) 55%, transparent),
      0 0 2.4cqw color-mix(in srgb, var(--pa) 30%, transparent);
  }
  .scr.px .wd.black .z {
    background: #000;
  }
  .scr.px .wd.color > :nth-child(1) {
    background: #1f7a5c;
  }
  .scr.px .wd.color > :nth-child(2) {
    background: #ffd35c;
  }
  .scr.px .wd.color > :nth-child(3) {
    background: #a7d8ff;
  }
  .scr.px > .isl {
    border-radius: 0 0 0.6cqw 0.6cqw;
  }
  .scr.px > .z :is(s, u, .bx, .wg i),
  .scr.px .wd u,
  .bar.px s {
    border-radius: 0;
  }
  .bar.px .full {
    border-radius: 0;
  }
</style>
