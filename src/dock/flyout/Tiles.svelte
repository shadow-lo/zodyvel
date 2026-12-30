<script lang="ts">
  // Dock widget'larının ayar paneli (eskiz: design/dock-widget-ayar.html, "Tek panel"): solda bütün widget'lar ve hazır
  // düzenler, sağda seçilenin ayarı. Dock'ta sağ tıklanan karo seçili gelir; Dock düzenleme kipindedir, karolar
  // sürüklenerek de sıralanır. Önizlemeler örnek veriyle çizilir: bu pencere canlı veri komutlarını istemez.
  import { onMount } from 'svelte';
  import { call, inTauri, on, send } from '../../lib/ipc';
  import type { Settings } from '../../lib/types';
  import DockTile from '../DockTile.svelte';
  import TileIcon from '../TileIcon.svelte';
  import Pix from './Pix.svelte';
  import { TILE_PIXELS } from './pixel-panel';
  import { missingTiles, sampleData } from '../tile-view';
  import { t } from '../../lib/i18n';
  import { applyPreset, cleanTiles, lookOf, PRESETS, shiftTile, TILE_IDS, TILES, type Looks, type TileId, type TileLook } from '../tiles';

  let { settings }: { settings?: Settings } = $props();

  type Prefs = { widgets?: string[]; looks?: Looks; size?: 'large' | 'compact' };
  let chosen = $state<TileId[]>([]);
  let looks = $state.raw<Looks>({});
  let small = $state(false);
  let sel = $state<TileId>('ai');
  /** Dock'ta şu an çizilenler ve biçimleri (Dock.svelte bildirir); bilinmiyorsa null. */
  let placed = $state<Partial<Record<TileId, string>> | null>(null);
  /** Hazır düzen uygulanmadan önceki hâl; başka bir değişiklikte unutulur. */
  let before = $state.raw<{ widgets: TileId[]; looks: Looks } | null>(null);

  const data = sampleData();
  const missing = $derived(missingTiles(settings));
  const order = $derived([...chosen, ...TILE_IDS.filter(id => !chosen.includes(id))]);
  const info = $derived(TILES[sel]);
  const look = $derived(lookOf(looks, sel));
  const at = $derived(chosen.indexOf(sel));

  function read(d: { prefs: Prefs } | undefined) {
    if (!d) return;
    chosen = cleanTiles(d.prefs.widgets);
    looks = d.prefs.looks ?? {};
    small = d.prefs.size === 'compact';
  }
  function save(widgets: TileId[], next: Looks = looks, undo: typeof before = null) {
    before = undo;
    chosen = widgets;
    looks = next;
    void call('dock_tiles', { widgets, looks: next });
  }
  const toggle = (id: TileId) => save(chosen.includes(id) ? chosen.filter(t => t !== id) : [...chosen, id]);
  const change = (patch: Partial<TileLook>) => save(chosen, { ...looks, [sel]: { ...look, ...patch } });
  function preset(name: string) {
    const old = before ?? { widgets: chosen, looks };
    const next = applyPreset(name, looks);
    save(next.widgets, next.looks, old);
    if (next.widgets[0]) select(next.widgets[0]);
  }
  function select(id: TileId) {
    sel = id;
    send('dock://pick', id);
  }
  /** Satırın sağındaki kısa durum. */
  function noteOf(id: TileId): string {
    if (!chosen.includes(id)) return '';
    if (missing[id]) return 'modülü kapalı';
    if (!placed) return '';
    if (!placed[id]) return 'yer yok';
    return placed[id] === 'mini' && lookOf(looks, id).form !== 'mini' ? 'yer az, daraldı' : '';
  }

  onMount(() => {
    void call<{ prefs: Prefs }>('dock_get').then(read);
    if (import.meta.env.DEV && !inTauri) {
      const q = new URLSearchParams(location.search);
      read({ prefs: { widgets: ['ai', 'music', 'weather', 'water', 'system'], size: q.has('ince') ? 'compact' : 'large' } });
      sel = (q.get('sec') as TileId | null) ?? 'system';
    }
    const stops = [
      on<{ prefs: Prefs }>('dock://state', read),
      on<TileId | null>('dock://pick', id => id && (sel = id)),
      on<Partial<Record<TileId, string>>>('dock://placed', p => (placed = p)),
    ];
    send('dock://pick-ask');
    return () => stops.forEach(stop => stop());
  });
</script>

{#snippet seg(label: string, value: boolean, off: string, onText: string, set: (v: boolean) => void)}
  <div class="opt">
    <h4>{label}</h4>
    <div class="seg" role="group" aria-label={label}>
      <button type="button" class:on={!value} aria-pressed={!value} onclick={() => set(false)}>{off}</button>
      <button type="button" class:on={value} aria-pressed={value} onclick={() => set(true)}>{onText}</button>
    </div>
  </div>
{/snippet}

<div class="cols">
  <section>
    <h3>Dock widget'ları</h3>
    <h4>Hazır düzenler</h4>
    <div class="pre">
      {#each Object.keys(PRESETS) as name (name)}<button type="button" class="tb" onclick={() => preset(name)}>{t(name)}</button>{/each}
      {#if before}<button type="button" class="tb back" onclick={() => before && save(before.widgets, before.looks)}>Geri al</button>{/if}
    </div>
    <ul>
      {#each order as id (id)}
        {@const on = chosen.includes(id)}
        {@const note = noteOf(id)}
        <li class:sel={sel === id} class:off={!on}>
          <button type="button" class="pick" aria-pressed={sel === id} onclick={() => select(id)}>
            <Pix name={TILE_PIXELS[id]}><TileIcon {id} /></Pix><span>{TILES[id].name}</span>{#if note}<small>{note}</small>{/if}
          </button>
          <button type="button" class="knob" role="switch" aria-checked={on} aria-label="{TILES[id].name}: Dock'ta göster" onclick={() => toggle(id)}></button>
        </li>
      {/each}
    </ul>
  </section>

  <section class="one">
    <div class="card">
      <h3><Pix name={TILE_PIXELS[sel]} box={22}><TileIcon id={sel} size={22} /></Pix>{info.name}</h3>
      {#if missing[sel]}<p class="warn">{missing[sel]} Ayarlar'dan açınca Dock'ta görünür.</p>{/if}
      <h4>Ne göstersin</h4>
      <div class="forms">
        {#each Object.entries(info.forms) as [form, f] (form)}
          <button type="button" class:on={look.form === form} aria-pressed={look.form === form} onclick={() => change({ form })}>
            <DockTile id={sel} {form} {small} {data} />{f.name}
          </button>
        {/each}
      </div>
      <div class="two">
        {#if info.need}{@render seg('Ne zaman görünsün', look.need, 'Hep', info.need, need => change({ need }))}{/if}
        {#if info.act}{@render seg('Tıklayınca', look.act, 'Panel aç', info.act, act => change({ act }))}{/if}
      </div>
      <div class="foot">
        {#if at < 0}
          <button type="button" class="tb main" onclick={() => toggle(sel)}>Dock'a ekle</button>
        {:else}
          <button type="button" class="tb" disabled={at === 0} onclick={() => save(shiftTile(chosen, sel, -1))}>Sola al</button>
          <button type="button" class="tb" disabled={at === chosen.length - 1} onclick={() => save(shiftTile(chosen, sel, 1))}>Sağa al</button>
        {/if}
      </div>
    </div>
    <div class="end">
      <p>Örnekler gösterim içindir. Sırayı Dock'ta sürükleyerek de değiştir.</p>
      <button type="button" class="tb main done" onclick={() => void call('widgets_edit', { target: 'dock', on: false })}>Bitti</button>
    </div>
  </section>
</div>

<style>
  .cols {
    display: grid;
    grid-template-columns: 318px minmax(0, 1fr);
    gap: 18px;
    padding: 8px;
  }
  section {
    display: flex;
    flex-direction: column;
    min-width: 0;
  }
  h3 {
    margin: 0;
    display: flex;
    align-items: center;
    gap: 10px;
    font-size: 16px;
    font-weight: 700;
  }
  h4 {
    margin: 14px 0 7px;
    font-size: 13px;
    font-weight: 600;
    color: var(--text-2);
  }
  p {
    margin: 0;
    font-size: 12.5px;
    line-height: 1.4;
    color: var(--text-3);
  }
  .warn {
    margin-top: 10px;
    color: var(--amber);
  }
  button {
    border: 0;
    background: none;
    color: inherit;
    font: inherit;
    cursor: pointer;
  }
  button:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 2px;
  }
  .tb {
    white-space: nowrap;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    height: 34px;
    padding: 0 13px;
    border-radius: 11px;
    background: var(--surface-2);
    font-size: 13px;
    font-weight: 600;
  }
  .tb:hover {
    background: var(--surface-3);
  }
  .tb.main {
    background: var(--accent);
    color: var(--on-accent);
  }
  .tb:disabled {
    opacity: 0.35;
    pointer-events: none;
  }
  .pre {
    display: flex;
    gap: 6px;
  }
  .pre .tb {
    flex: 1;
    padding: 0;
  }
  .pre .back {
    color: var(--accent);
  }
  ul {
    margin: 10px 0 0;
    padding: 0;
    display: grid;
    gap: 3px;
    list-style: none;
  }
  li {
    display: flex;
    align-items: center;
    height: 39px;
    padding-right: 9px;
    border-radius: 12px;
  }
  li:hover {
    background: var(--surface);
  }
  li.sel {
    background: var(--surface-3);
  }
  .pick {
    flex: 1;
    min-width: 0;
    height: 100%;
    padding: 0 10px 0 11px;
    display: flex;
    align-items: center;
    gap: 11px;
    border-radius: 12px;
    font-size: 14px;
    font-weight: 600;
    text-align: left;
  }
  .pick span {
    flex: 1;
    white-space: nowrap;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .pick small {
    flex: 0 0 auto;
    max-width: 50%;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    font-size: 12px;
    font-weight: 500;
    color: var(--text-3);
  }
  .off .pick {
    color: var(--text-2);
  }
  .knob {
    flex: none;
    width: 34px;
    height: 20px;
    padding: 0;
    border-radius: 10px;
    background: var(--surface-3);
  }
  .knob::after {
    content: '';
    display: block;
    width: 16px;
    height: 16px;
    margin: 2px;
    border-radius: 50%;
    background: var(--text);
    transition: transform 140ms ease-out;
  }
  .knob[aria-checked='true'] {
    background: var(--accent);
  }
  .knob[aria-checked='true']::after {
    background: var(--on-accent);
    transform: translateX(14px);
  }
  .card {
    flex: 1;
    display: flex;
    flex-direction: column;
    padding: 16px;
    border-radius: 18px;
    background: var(--surface);
  }
  .forms {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }
  .forms > button {
    flex: 1 0 auto;
    display: grid;
    justify-items: center;
    gap: 8px;
    padding: 12px 12px 9px;
    border-radius: 16px;
    background: var(--island);
    color: var(--text-2);
    font-size: 13px;
    font-weight: 600;
  }
  .forms > button:hover {
    color: var(--text);
  }
  .forms > button.on {
    box-shadow: inset 0 0 0 2px var(--accent);
    color: var(--text);
  }
  .two {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 0 14px;
  }
  .seg {
    display: flex;
    gap: 2px;
    padding: 3px;
    border-radius: 13px;
    background: var(--surface);
  }
  .seg button {
    flex: 1;
    height: 34px;
    padding: 0 8px;
    border-radius: 10px;
    color: var(--text-2);
    font-size: 13px;
    font-weight: 600;
    white-space: nowrap;
  }
  .seg button:hover {
    color: var(--text);
  }
  .seg button.on {
    background: var(--surface-3);
    color: var(--text);
  }
  .foot,
  .end {
    display: flex;
    align-items: center;
    gap: 8px;
    padding-top: 14px;
  }
  .foot {
    margin-top: auto;
  }
  .end {
    justify-content: space-between;
  }
  .done {
    padding: 0 22px;
  }
  @media (max-width: 860px) {
    .cols {
      grid-template-columns: 250px minmax(0, 1fr);
      gap: 12px;
    }
    .two {
      grid-template-columns: 1fr;
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .knob::after {
      transition: none;
    }
  }
</style>
