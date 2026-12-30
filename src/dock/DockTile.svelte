<script lang="ts">
  // Dock karosu ("Dolgulu" görünüm, eskiz: design/dock-widget-ayar.html). Karonun kendisi gösterge: su yükselir, CPU
  // grafiği arkada akar, kapak kenara taşar. Zemin siyah (--dock-card), dolgular nötr; vurgu rengi yalnız halkada,
  // çubukta ve üstüne gelinen düğmede, mavi yalnız suda.
  // Yalnız çizer: veri `data` ile gelir, tıklama `onact` ile Dock'a döner. `onact` yoksa (ayar panelindeki önizleme)
  // düğme de yoktur. Biçimler ve genişlikler tiles.ts, içerik kararları tile-view.ts.
  import { untrack } from 'svelte';
  import { waterFill } from '../lib/home';
  import { waterPace } from '../lib/water';
  import Px from '../island/parts/Px.svelte';
  import { led } from '../lib/pixel';
  import { usePixel } from '../lib/pixel-look';
  import Zody from '../mascot/Zody.svelte';
  import type { ZodyMood } from '../lib/types';
  import Glyph, { type GlyphName } from '../widgets/Glyph.svelte';
  import { weatherWidget } from '../widgets/extra';
  import { musicWidget, systemWidget, timerWidget, todosWidget } from '../widgets/model';
  import WxIcon from './flyout/WxIcon.svelte';
  import { wxKind } from './flyout/widgets';
  import TileIcon from './TileIcon.svelte';
  import { aiLines, areaPath, calendarTile, doneShare, githubTile, limitRows, tileTitle, warmthPath, type TileAct, type TileData } from './tile-view';
  import { formW, TILES, type TileId } from './tiles';

  type Props = { id: TileId; form: string; small?: boolean; data: TileData; act?: boolean; open?: boolean; onact?: (what: TileAct) => void; onart?: () => void };
  let { id, form, small = false, data, act = false, open = false, onact, onart }: Props = $props();

  // Dock'un ve ayar panelindeki önizlemenin Piksel görünümü (pixel-dock.css).
  const px = usePixel();
  const mini = $derived(form === 'mini');
  const MOOD: Record<TileData['zody']['state'], ZodyMood> = { idle: 'idle', working: 'working', approval: 'attention', done: 'done', error: 'error' };
  const ai = $derived(id === 'ai' ? aiLines(data.zody) : null);
  const limits = $derived(id === 'ai' && form === 'limit' ? limitRows(data.limits, data.now) : null);
  const music = $derived(id === 'music' ? musicWidget(data.music) : null);
  const weather = $derived(id === 'weather' ? weatherWidget(data.weather) : null);
  const hours = $derived(weather?.hours.slice(0, small ? 3 : 4) ?? []);
  const warmth = $derived(id === 'weather' ? warmthPath(data.weather, 100, 54) : null);
  const level = $derived(waterFill(data.glasses, data.waterGoal));
  const pace = $derived(waterPace(new Date(data.now), data.waterFrom, data.waterTo));
  const system = $derived(id === 'system' ? systemWidget(data.load) : null);
  const graph = $derived(id === 'system' && (form === 'halka' || form === 'cubuk') ? areaPath(data.cpu, 100, 54, 14) : null);
  const chart = $derived(id === 'system' && form === 'grafik' ? areaPath(data.cpu, 76, 36, 2, Math.max(50, ...data.cpu)) : null);
  const todos = $derived(id === 'todos' ? todosWidget(data.todos, 1) : null);
  const nextTodo = $derived(todos?.rows[0] && !todos.rows[0].done ? todos.rows[0] : null);
  const git = $derived(id === 'github' ? githubTile(data.nobet) : null);
  const plan = $derived(id === 'calendar' ? calendarTile(data.now, data.events) : null);
  const RINGS = ['var(--accent)', 'var(--text-2)'];
  const TONES = { bad: 'var(--red)', warn: 'var(--amber)', ok: 'var(--green)', idle: 'var(--text-3)' };

  // Saniye tiki yalnız sayaç çalışırken.
  let tick = $state(untrack(() => data.now));
  const timer = $derived(id === 'timer' ? timerWidget(data.meters, Math.max(tick, data.now)) : null);
  const running = $derived(timer?.running ?? false);
  $effect(() => {
    if (!running || !onact) return;
    tick = Date.now();
    const t = setInterval(() => (tick = Date.now()), 1000);
    return () => clearInterval(t);
  });

  // Bardak ekledikten sonra kısa süre "+" geri al düğmesi olur.
  const UNDO_MS = 4000;
  let undo = $state(false);
  let undoTimer: ReturnType<typeof setTimeout> | undefined;
  function drink() {
    onact?.('drink');
    clearTimeout(undoTimer);
    undo = true;
    undoTimer = setTimeout(() => (undo = false), UNDO_MS);
  }
  function takeBack() {
    clearTimeout(undoTimer);
    undo = false;
    onact?.('undo');
  }
  $effect(() => () => clearTimeout(undoTimer));

  const press = () => (id === 'water' && act ? drink() : onact?.('press'));
  const what = $derived(act && TILES[id].act ? TILES[id].act : 'Panel aç');
  const sys = (i: number) => system?.[i]?.value ?? '–';
</script>

{#snippet go(label: string, run: () => void, glyph: GlyphName | 'plus' | 'undo', quiet = false, off = false)}
  <svelte:element this={onact ? 'button' : 'span'} role={onact ? undefined : 'presentation'} class="go" class:quiet class:off type={onact ? 'button' : undefined} aria-label={onact ? label : undefined} title={onact ? label : undefined} disabled={onact ? off : undefined} onclick={onact ? run : undefined}>
    <Px name={glyph === 'undo' || glyph === 'reset' ? 'loop' : glyph} size={small ? 11 : 14}>{#if glyph === 'plus' || glyph === 'undo'}
      <svg viewBox="0 0 24 24" aria-hidden="true"><path d={glyph === 'plus' ? 'M12 5v14M5 12h14' : 'M9 5L4 10l5 5M4.5 10H14a5.5 5.500 0 0 1 0 11h-3'} /></svg>
    {:else}<Glyph name={glyph} size={small ? 11 : 13} />{/if}</Px>
  </svelte:element>
{/snippet}
{#snippet bar(label: string, pct: number, hot: string | null)}
  <span><small>{label}</small><i class="tr"><i style:transform="scaleX({pct / 100})" style:background={hot}></i></i><b>%{pct}</b></span>
{/snippet}
{#snippet ring(share: number, r: number, color: string)}
  {@const len = 2 * Math.PI * r}
  <circle cx="22" cy="22" {r} style:stroke={color} opacity="0.24" />
  {#if share > 0}<circle cx="22" cy="22" {r} style:stroke={color} stroke-linecap="round" stroke-dasharray="{len * Math.min(1, Math.max(share, 0.01))} {len}" transform="rotate(-90 22 22)" />{/if}
{/snippet}
{#snippet two(a: string, b: string, big = false)}
  <span class="tx"><b class:n={big} {...led(big && !!px?.on, a)}>{a}</b>{#if !small}<small>{b}</small>{/if}</span>
{/snippet}
{#snippet dial()}
  <svg class="rings thin" viewBox="0 0 44 44" aria-hidden="true">
    {@render ring(timer?.left ?? 0, 19, 'var(--accent)')}
    <text x="22" y="27" text-anchor="middle">{timer ? (timer.finished ? '0' : Math.ceil(timer.leftMs / 60_000)) : '–'}</text>
  </svg>
{/snippet}

<div class="tl t-{id}" class:mini class:small class:open style:width="{formW(id, form, small)}px" title={tileTitle(id, data)}>
  <!-- Dolgular: yazıların arkasında, yalnız transform ile değişir. -->
  {#if id === 'water'}
    <span class="fx level" style:transform="translateY({100 - level * 100}%)" aria-hidden="true"></span>
    <!-- Gün bitince çizgi üst köşede yarım bir leke gibi kalıyordu: eksik zaten dolgudan belli. -->
    {#if level < 1 && pace > 0 && pace < 1}<span class="fx pace" style:transform="translateY({100 - pace * 100}%)" aria-hidden="true"></span>{/if}
  {:else if warmth}
    <svg class="fx" viewBox="0 0 100 54" preserveAspectRatio="none" aria-hidden="true"><path class="fill" d={warmth} /></svg>
  {:else if graph}
    <svg class="fx" viewBox="0 0 100 54" preserveAspectRatio="none" aria-hidden="true"><path class="fill" d={graph.area} /></svg>
  {:else if id === 'todos'}
    <span class="fx part" style:transform="scaleX({doneShare(data.todos)})" aria-hidden="true"></span>
  {:else if id === 'timer' && form === 'sure'}
    <span class="fx part" style:transform="scaleX({timer?.left ?? 0})" aria-hidden="true"></span>
  {:else if git?.bars.length}
    <span class="strip" aria-hidden="true">{#each git.bars as tone, i (i)}<i style:background={TONES[tone]}></i>{/each}</span>
  {/if}
  {#if onact}<button type="button" class="hit" aria-expanded={act ? undefined : open} onclick={press} aria-label="{TILES[id].name}: {tileTitle(id, data)}. {what}"></button>{/if}

  {#if id === 'ai'}
    {#if form === 'limit'}
      {#if limits}
        <span class="bars">{#each limits as r, i (i)}{@render bar(r.label, r.left, r.tone === 'bad' ? 'var(--red)' : r.tone === 'warn' ? 'var(--amber)' : null)}{/each}</span>
      {:else}{@render two('Hak bilinmiyor', 'Henüz veri yok')}{/if}
    {:else}
      <span class="face"><Zody mood={MOOD[data.zody.state]} size={small ? 24 : 38} /></span>
      {#if mini}
        {#if data.zody.approvals > 0 || data.zody.state === 'error'}<i class="dot" style:background={data.zody.state === 'error' ? 'var(--red)' : 'var(--amber)'}></i>{/if}
      {:else if ai}{@render two(ai.a, ai.b)}{/if}
    {/if}
  {:else if id === 'music'}
    <svelte:element this={onart ? 'button' : 'span'} class="art" class:bare={!data.artUrl} role={onart ? undefined : 'presentation'} type={onart ? 'button' : undefined} onclick={onart} aria-label={onart ? 'Panel aç' : undefined}>
      {#if data.artUrl}<img src={data.artUrl} alt="" draggable="false" />{:else}<Px name="note" size={small ? 14 : 21}><Glyph name="note" size={small ? 15 : 21} /></Px>{/if}
    </svelte:element>
    {#if form === 'ad'}
      {@render two(music?.title ?? 'Müzik', music ? music.artist || music.app || 'Çalıyor' : 'Çalan yok')}
      {#if music}{@render go(music.playing ? 'Duraklat' : 'Oynat', () => onact?.('toggle'), music.playing ? 'pause' : 'play', false, !music.canToggle)}{/if}
    {:else if form === 'dugme'}
      <span class="keys">
        {@render go('Önceki', () => onact?.('prev'), 'prev', true, !music?.canPrev)}
        {@render go(music?.playing ? 'Duraklat' : 'Oynat', () => onact?.('toggle'), music?.playing ? 'pause' : 'play', false, !music?.canToggle)}
        {@render go('Sonraki', () => onact?.('next'), 'next', true, !music?.canNext)}
      </span>
    {/if}
  {:else if id === 'weather'}
    {#if !weather || !data.weather}
      {@render two(small || mini ? '–' : 'Hava', 'Yükleniyor')}
    {:else if mini}<b class="n">{weather.temp}</b>
    {:else if form === 'saat' && hours.length}
      <span class="hours">{#each hours as h (h.label)}<span><small>{h.label}</small><b>{h.temp}</b></span>{/each}</span>
    {:else}
      <span class="ic"><WxIcon kind={wxKind(data.weather.code, data.weather.isDay)} size={small ? 18 : 31} /></span>
      {@render two(weather.temp, weather.today, true)}
    {/if}
  {:else if id === 'water'}
    {#if form === 'bardak'}
      <span class="cups" aria-hidden="true">{#each { length: Math.min(12, data.waterGoal) } as _, i (i)}<i class:full={i < data.glasses * Math.min(1, 12 / data.waterGoal)}></i>{/each}</span>
    {:else}<b class="n">{data.glasses}<em>/{data.waterGoal}</em></b>{/if}
    {#if !mini}
      {#if undo && data.glasses > 0}{@render go('Son bardağı geri al', takeBack, 'undo')}{:else}{@render go('Bardak ekle', drink, 'plus')}{/if}
    {/if}
  {:else if id === 'system'}
    {#if form === 'cubuk'}
      {#if system}<span class="bars three">{#each system.slice(0, small ? 2 : 3) as r (r.key)}{@render bar(r.label, r.pct, r.hot ? 'var(--red)' : null)}{/each}</span>{:else}{@render two('Sistem', 'Ölçülüyor')}{/if}
    {:else if form === 'grafik'}
      <svg class="chart" viewBox="0 0 76 36" preserveAspectRatio="none" aria-hidden="true">{#if chart}<path class="fill" d={chart.area} /><path class="line" d={chart.line} />{/if}</svg>
      {@render two(sys(0), 'CPU', true)}
    {:else}
      <svg class="rings" viewBox="0 0 44 44" aria-hidden="true">{#each RINGS as c, i (c)}{@render ring((system?.[i]?.pct ?? 0) / 100, 19 - i * 7.5, system?.[i]?.hot ? 'var(--red)' : c)}{/each}</svg>
      {#if !mini}
        {#if small}<b>{sys(0)}</b>{:else}<span class="pair">{#each RINGS as c, i (c)}<span><small>{i ? 'RAM' : 'CPU'}</small><b>{sys(i)}</b></span>{/each}</span>{/if}
      {/if}
    {/if}
  {:else if id === 'todos'}
    {#if mini}<b class="n">{todos?.open ?? 0}</b>
    {:else if form === 'sira'}
      {#if nextTodo}
        <svelte:element this={onact ? 'button' : 'span'} class="check" role={onact ? undefined : 'presentation'} type={onact ? 'button' : undefined} onclick={onact ? () => onact('todo') : undefined} aria-label={onact ? `Bitir: ${nextTodo.text}` : undefined}></svelte:element>
        {@render two(nextTodo.text, (todos?.open ?? 0) > 1 ? `${(todos?.open ?? 1) - 1} iş daha` : 'Son iş')}
      {:else}{@render two(todos?.done ? 'Hepsi bitti' : 'İş yok', 'Yeni iş ekle')}{/if}
    {:else}
      <span class="ic"><Px name="todo" size={small ? 17 : 24}><TileIcon id="todos" size={small ? 17 : 24} /></Px></span>
      {@render two(String(todos?.open ?? 0), todos?.open ? 'iş kaldı' : todos?.done ? 'hepsi bitti' : 'iş yok', true)}
    {/if}
  {:else if id === 'timer'}
    {#if mini}{@render dial()}
    {:else if form === 'halka'}
      {@render dial()}
      {@render two(timer?.name ?? 'Sayaç', !timer ? 'Henüz yok' : timer.finished ? 'Bitti' : running ? 'Sürüyor' : 'Bekliyor')}
    {:else}
      {@render two(timer ? (timer.finished ? 'Bitti' : timer.label) : 'Sayaç', timer?.name ?? 'Henüz yok', !!timer)}
      {#if timer}{@render go(running ? 'Duraklat' : 'Başlat', () => onact?.('timer'), running ? 'pause' : 'play')}{/if}
    {/if}
  {:else if id === 'github' && git}
    {#if form === 'sayi' && git.counts.length}
      <span class="counts">{#each git.counts as c (c.tone)}<span class:none={!c.n}><i style:background={TONES[c.tone]}></i><b>{c.n}</b></span>{/each}</span>
    {:else}
      <span class="ic"><Px name="branch" size={small ? 18 : 26}><TileIcon id="github" size={small ? 18 : 26} /></Px></span>
      {#if mini}{#if git.bars.length}<i class="dot" style:background={TONES[git.tone]}></i>{/if}{:else}{@render two(git.a, git.b)}{/if}
    {/if}
  {:else if plan}
    <span class="day"><b class="n">{plan.day}</b>{#if !small}<small>{plan.short}</small>{/if}</span>
    {#if !mini}{@render two(small ? plan.line : plan.a, plan.b)}{/if}
  {/if}
</div>

<style>
  .tl {
    position: relative;
    isolation: isolate;
    flex: none;
    box-sizing: border-box;
    height: 54px;
    padding: 0 11px;
    display: flex;
    align-items: center;
    gap: 10px;
    border-radius: 16.7px;
    overflow: hidden;
    background: var(--dock-card);
    box-shadow: inset 0 0 0 1px var(--dock-card-line);
    color: var(--text);
    font: 600 12.5px/1.3 'Segoe UI Variable Text', 'Segoe UI', sans-serif;
    white-space: nowrap;
  }
  .small {
    height: 36px;
    padding: 0 8px;
    gap: 7px;
    border-radius: 11px;
    font-size: 12px;
  }
  .mini {
    padding: 0;
    justify-content: center;
  }
  /* Bütün karo tek düğme; üstündeki küçük düğmeler kendi işini yapar. */
  .hit {
    position: absolute;
    inset: 0;
    border-radius: inherit;
  }
  .hit::after {
    content: '';
    position: absolute;
    inset: 0;
    border-radius: inherit;
    background: var(--surface);
    opacity: 0;
    transition: opacity 140ms ease;
  }
  .hit:hover::after {
    opacity: 1;
  }
  /* Paneli açık olan karo. */
  .tl.open {
    box-shadow: inset 0 0 0 1.5px var(--accent);
  }
  .open .hit::after {
    opacity: 1;
  }
  .hit:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: -2px;
  }
  .tl > :not(.hit, .go, .keys, .art, .check, .fx, .strip) {
    position: relative;
    pointer-events: none;
  }
  .go,
  .keys,
  .art,
  .check {
    position: relative;
  }
  .fx {
    position: absolute;
    inset: 0;
    z-index: -1;
    width: 100%;
    height: 100%;
    pointer-events: none;
  }
  .fill {
    fill: var(--text);
    opacity: 0.12;
  }
  .level {
    background: var(--dock-water);
    opacity: 0.34;
    transition: transform 500ms cubic-bezier(0.2, 0.8, 0.2, 1);
  }
  /* Bu saate kadar içilmiş olması beklenen: sağ kenarda kısa çizgi. */
  .pace::before {
    content: '';
    position: absolute;
    top: 0;
    right: 0;
    width: 6px;
    height: 2px;
    background: var(--text);
  }
  .part {
    background: var(--text);
    opacity: 0.12;
    transform-origin: 0 0;
    transition: transform 300ms var(--ease);
  }
  .strip {
    position: absolute;
    inset: auto 0 0;
    height: 3px;
    display: flex;
    gap: 2px;
    pointer-events: none;
  }
  .strip i {
    flex: 1;
  }
  .tx {
    flex: 1;
    min-width: 0;
    display: grid;
    text-align: left;
  }
  .tx b,
  .tx small {
    overflow: hidden;
    text-overflow: ellipsis;
  }
  small {
    font-size: 11.5px;
    font-weight: 500;
    color: var(--text-2);
  }
  .n {
    font: 700 20px/1.12 'Segoe UI Variable Display', 'Segoe UI', sans-serif;
    font-variant-numeric: tabular-nums;
  }
  .n em {
    font-style: normal;
    font-size: 0.62em;
    opacity: 0.75;
  }
  .small .n {
    font-size: 14px;
  }
  .ic,
  .face {
    flex: none;
    display: grid;
    place-items: center;
    color: var(--text-2);
  }
  .dot {
    position: absolute !important;
    top: 6px;
    right: 6px;
    width: 9px;
    height: 9px;
    border-radius: 50%;
    box-shadow: 0 0 0 2.5px var(--dock-card);
  }
  .small .dot {
    top: 4px;
    right: 4px;
    width: 7px;
    height: 7px;
  }
  .art {
    flex: none;
    width: 62px;
    height: 54px;
    margin: 0 -4px 0 -11px;
    display: grid;
    place-items: center;
    overflow: hidden;
    color: var(--text-2);
    /* Kapak karonun kenarına taşar, sağda siyaha karışır. */
    mask-image: linear-gradient(90deg, black 45%, transparent);
  }
  .art.bare {
    width: 46px;
    margin-right: -8px;
    mask-image: none;
  }
  .small .art {
    width: 42px;
    height: 36px;
    margin-left: -8px;
  }
  .small .art.bare {
    width: 32px;
    margin-right: -6px;
  }
  .mini .art {
    width: 100%;
    margin: 0;
    mask-image: none;
  }
  .art img {
    width: 100%;
    height: 100%;
    object-fit: cover;
    pointer-events: none;
  }
  .keys {
    flex: 1;
    display: flex;
    justify-content: space-between;
  }
  .go {
    flex: none;
    width: 30px;
    height: 30px;
    display: grid;
    place-items: center;
    border-radius: 50%;
    background: var(--surface-3);
    color: var(--text);
    transition: transform 120ms ease-out;
  }
  .small .go {
    width: 24px;
    height: 24px;
  }
  .t-water .go {
    margin-left: auto;
  }
  .go.quiet {
    background: none;
  }
  button.go:hover {
    background: var(--accent);
    color: var(--on-accent);
  }
  button.go.quiet:hover {
    background: var(--surface-3);
    color: var(--text);
  }
  button.go:active {
    transform: scale(0.9);
  }
  .go.off,
  .go:disabled {
    opacity: 0.4;
    pointer-events: none;
  }
  .go:focus-visible,
  .check:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 1px;
  }
  .go svg {
    width: 14px;
    height: 14px;
    fill: none;
    stroke: currentColor;
    stroke-width: 2.6;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
  .small .go svg {
    width: 11px;
    height: 11px;
  }
  .check {
    flex: none;
    width: 20px;
    height: 20px;
    border-radius: 7px;
    box-shadow: inset 0 0 0 2px var(--accent);
  }
  button.check:hover {
    background: var(--accent);
  }
  .small .check {
    width: 16px;
    height: 16px;
    border-radius: 5px;
  }
  .hours {
    flex: 1;
    display: flex;
    justify-content: space-between;
  }
  .hours span {
    display: grid;
    justify-items: center;
    gap: 1px;
  }
  .hours b {
    font-size: 14px;
    font-variant-numeric: tabular-nums;
  }
  .small .hours span {
    display: flex;
    align-items: baseline;
    gap: 4px;
  }
  .small .hours b {
    font-size: 12.5px;
  }
  .small .hours small {
    font-size: 10.5px;
  }
  .cups {
    flex: 1;
    height: 24px;
    display: flex;
    gap: 3px;
  }
  .cups i {
    flex: 1;
    border-radius: 3px;
    background: var(--surface-3);
  }
  .cups i.full {
    background: var(--dock-water);
  }
  .small .cups {
    height: 16px;
    gap: 2px;
  }
  .bars {
    flex: 1;
    display: grid;
    gap: 5px;
  }
  .bars.three {
    gap: 0;
  }
  .bars > span {
    display: grid;
    grid-template-columns: 32px 1fr 32px;
    align-items: center;
    gap: 6px;
  }
  .bars.three > span {
    line-height: 1.2;
  }
  .bars small {
    font-size: 11px;
  }
  .bars b {
    font-size: 11.5px;
    text-align: right;
    font-variant-numeric: tabular-nums;
  }
  .tr {
    height: 4px;
    border-radius: 2px;
    background: var(--surface-3);
    overflow: hidden;
  }
  .tr i {
    display: block;
    height: 100%;
    background: var(--accent);
    transform-origin: 0 0;
    transition: transform 300ms var(--ease);
  }
  .small .bars {
    display: flex;
    justify-content: space-between;
    gap: 6px;
  }
  .small .bars > span {
    display: flex;
    gap: 4px;
  }
  .small .tr {
    display: none;
  }
  .rings {
    flex: none;
    width: 40px;
    height: 40px;
    fill: none;
    stroke-width: 5.5;
  }
  .rings.thin {
    stroke-width: 4;
  }
  .rings text {
    fill: var(--text);
    stroke: none;
    font: 700 13px 'Segoe UI Variable Text', 'Segoe UI', sans-serif;
  }
  .small .rings {
    width: 23px;
    height: 23px;
  }
  .small .rings text {
    font-size: 17px;
    transform: translateY(1.5px);
  }
  .pair {
    flex: 1;
    display: grid;
    gap: 1px;
  }
  .pair span {
    display: flex;
    justify-content: space-between;
    align-items: baseline;
  }
  .pair b,
  .small b {
    font-variant-numeric: tabular-nums;
  }
  .chart {
    flex: none;
    width: 76px;
    height: 36px;
  }
  .small .chart {
    width: 52px;
    height: 24px;
  }
  .line {
    fill: none;
    stroke: var(--accent);
    stroke-width: 1.8;
    stroke-linejoin: round;
    vector-effect: non-scaling-stroke;
  }
  .counts {
    flex: 1;
    display: flex;
    justify-content: space-between;
  }
  .counts span {
    display: flex;
    align-items: center;
    gap: 5px;
  }
  .counts .none {
    opacity: 0.45;
  }
  .counts i {
    width: 8px;
    height: 8px;
    border-radius: 50%;
  }
  .counts b {
    font-size: 15px;
  }
  .small .counts b {
    font-size: 13px;
  }
  .day {
    flex: none;
    display: grid;
    justify-items: center;
    line-height: 1.2;
  }
  .tl.t-calendar:not(.mini) .day {
    min-width: 26px;
  }
  @media (prefers-reduced-motion: reduce) {
    .level,
    .part,
    .tr i,
    .go,
    .hit::after {
      transition: none;
    }
  }
</style>
