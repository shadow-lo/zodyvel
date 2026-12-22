<script lang="ts">
  // Modüller (T1, design/tema-sekmeler.html §5): her modül tek satır (tutamak, simge, ad, kısa açıklama, anahtar).
  // En üstte "AI kullanmıyorum": AI modüllerini kapatır, kilitler; geri alınınca önceki hâlleri döner (lib/modules.ts).
  // Sıra tutamaktan sürükleyerek (fare olaylarıyla; Tauri'nin dosya bırakma dinleyicisi HTML sürükle-bırakı yutar)
  // ya da tutamağa odaklanıp ↑/↓ ile değişir. Kayan satırlar yalnız transform ile (flip).
  import { onMount } from 'svelte';
  import { flip } from 'svelte/animate';
  import { call, on } from '../../lib/ipc';
  import { data } from '../../lib/store.svelte';
  import { MODULE_GROUPS, MODULES, isOn, move, noAi, ordered, setNoAi, setOn, type ModuleId, type ModuleRow } from '../../lib/modules';
  import Icon, { type IconName } from '../Icon.svelte';
  import { go, ui, update } from '../state.svelte';

  const off = $derived(noAi(data.settings));
  /** Sürüklerken ekrandaki sıra; bırakınca kaydedilir. */
  let live: ModuleId[] | null = $state(null);
  const rows = $derived(ordered(live ?? data.settings.modules.order));
  const groups = $derived(MODULE_GROUPS.map(g => ({ ...g, rows: rows.filter(r => r.group === g.id) })));

  // AI kapalıyken Zodyvel köprü olaylarını yok sayar; araçlardaki kayıtlar kalırsa köprü her olayda bir anlığına
  // açılıp kapanır. Kaldırmak kullanıcının seçimi (Bağlantılar'da önizleme + yedekle), kendiliğinden yapılmaz.
  const names = { claude: 'Claude Code', codex: 'Codex' } as const;
  const hooked = $derived(ui.connections.filter(c => c.installed).map(c => names[c.provider]));

  // Dock'un ayarı settings.json'da değil, kendi dosyasında (dock.json): buradan okunur ve yazılır.
  type DockState = { prefs: { enabled: boolean }; taskbarHidden: boolean; error: string | null };
  let dock = $state<DockState | null>(null);
  let dockBusy = $state(false);
  onMount(() => {
    void call<DockState>('dock_get').then(s => (dock = s ?? null));
    return on<DockState>('dock://state', s => (dock = s));
  });
  async function setDock(enabled: boolean): Promise<void> {
    if (!dock || dockBusy) return;
    dockBusy = true;
    dock = (await call<DockState>('dock_set', { prefs: { ...dock.prefs, enabled } })) ?? dock;
    dockBusy = false;
  }
  const active = (r: ModuleRow) => (r.id === 'dock' ? (dock?.prefs.enabled ?? false) : isOn(data.settings, r.id));
  function toggle(r: ModuleRow, value: boolean): void {
    if (r.id === 'dock') void setDock(value);
    else void update(s => setOn(s, r.id, value));
  }

  const locked = (r: ModuleRow) => off && !!r.ai;

  function save(order: ModuleId[]): void {
    const before = ordered(data.settings.modules.order).map(r => r.id);
    if (order.join() !== before.join()) void update(s => (s.modules.order = order));
  }

  // --- sürükle ---
  let dragging: ModuleId | null = $state(null);
  let list: HTMLElement | undefined = $state();

  function grab(e: PointerEvent, r: ModuleRow): void {
    if (e.button !== 0 || locked(r)) return;
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
    live = rows.map(x => x.id);
    dragging = r.id;
  }

  function drag(e: PointerEvent): void {
    if (!dragging || !live || !list) return;
    const row = MODULES.find(r => r.id === dragging)!;
    const peers = [...list.querySelectorAll<HTMLElement>(`[data-group="${row.group}"] [data-id]`)];
    // İmlecin üstünde ortası kalan satır sayısı = yeni sıra.
    const to = peers.filter(el => el.dataset.id !== dragging && e.clientY > el.getBoundingClientRect().top + el.offsetHeight / 2).length;
    const next = move(live, dragging, to);
    if (next.join() !== live.join()) live = next;
  }

  function drop(): void {
    if (live) save(live);
    live = null;
    dragging = null;
  }

  function key(e: KeyboardEvent, r: ModuleRow): void {
    if (e.key !== 'ArrowUp' && e.key !== 'ArrowDown') return;
    e.preventDefault();
    const peers = rows.filter(x => x.group === r.group);
    const at = peers.findIndex(x => x.id === r.id);
    save(move(rows.map(x => x.id), r.id, at + (e.key === 'ArrowUp' ? -1 : 1)));
  }
</script>

<header class="page-head">
  <h1>Modüller</h1>
  <p>Kapalı bir modül adada görünmez ve sistemden hiçbir veri okumaz. Sıra, Sekmeler temasında üstteki simgelerin sırası olur.</p>
</header>

<section class="group noai" class:on={off}>
  <label class="row">
    <span class="ic"><Icon name="eyes" /></span>
    <span class="tx">
      <b>AI kullanmıyorum</b>
      <small>AI Yöneticisi, Kokpit, Zody sohbeti ve işleri, Zody asistanı ve kullanım takibi gizlenir ve durur. İstediğin an geri açılır.</small>
    </span>
    <input class="switch" type="checkbox" role="switch" checked={off} onchange={e => update(s => setNoAi(s, e.currentTarget.checked))} />
  </label>
</section>

<div class="lists" bind:this={list}>
  {#each groups as g (g.id)}
    <section class="group" data-group={g.id}>
      <h3>{g.title}{#if g.id === 'ai' && off}<span class="tag">AI kullanmıyorum açık</span>{/if}</h3>
      {#each g.rows as r (r.id)}
        <div class="row mod" class:dim={locked(r)} class:held={dragging === r.id} data-id={r.id} animate:flip={{ duration: 160 }}>
          <button
            class="grip"
            disabled={locked(r)}
            aria-label="{r.title}: sırayı değiştir (↑/↓)"
            title="Sürükle ya da ↑/↓"
            onpointerdown={e => grab(e, r)}
            onpointermove={drag}
            onpointerup={drop}
            onpointercancel={drop}
            onkeydown={e => key(e, r)}><Icon name="grip" size={14} /></button>
          <label class="hit">
            <span class="ic"><Icon name={r.icon as IconName} /></span>
            <span class="tx">
              <b>{r.title}</b><small>{r.text}</small>
              {#if r.id === 'agents' && !data.settings.modules.agents && hooked.length}
                <span class="warn">
                  {hooked.join(' ve ')} bağlantısı hâlâ kurulu: her olayda köprü bir anlığına açılıp kapanır. Tamamen durdurmak için
                  <button class="link" onclick={() => go('baglanti')}>Bağlantılar'dan kaldır</button>.
                </span>
              {/if}
              {#if r.setup && isOn(data.settings, r.id)}
                <button class="link" onclick={() => go('kaynaklar')}>Hesabı Kaynaklar'da bağla</button>
              {/if}
              {#if r.id === 'weather' && active(r)}
                <button class="link" onclick={() => go('ozellikler')}>{data.settings.features.weatherCity ? `Şehir: ${data.settings.features.weatherCity}` : 'Şehir seç'}</button>
              {/if}
              {#if r.id === 'dock' && dock?.error}<span class="warn">{dock.error}</span>{/if}
              {#if r.id === 'dock' && active(r)}
                <button class="link" onclick={() => go('dock')}>Dock ayarları</button>
              {/if}
            </span>
            <input
              class="switch"
              type="checkbox"
              role="switch"
              disabled={locked(r) || (r.id === 'dock' && (dockBusy || !dock))}
              checked={active(r)}
              onchange={e => toggle(r, e.currentTarget.checked)} />
          </label>
        </div>
      {/each}
    </section>
  {/each}
</div>

<style>
  .noai.on {
    border-color: color-mix(in srgb, var(--accent) 45%, var(--line));
  }
  .group > h3 {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .tag {
    text-transform: none;
    letter-spacing: 0;
    font-weight: 500;
    color: var(--text-3);
  }
  .row.mod {
    gap: 8px;
    padding: 10px 18px 10px 8px;
    background: var(--surface);
  }
  .row.mod.held {
    position: relative;
    z-index: 1;
    box-shadow: 0 6px 18px rgb(0 0 0 / 0.28);
  }
  .row.mod.dim .hit {
    opacity: 0.45;
  }
  .grip {
    flex: none;
    width: 26px;
    height: 34px;
    display: grid;
    place-items: center;
    border-radius: 8px;
    color: var(--text-3);
    cursor: grab;
    touch-action: none;
  }
  .grip:hover:not(:disabled) {
    color: var(--text);
    background: var(--surface-2);
  }
  .held .grip {
    cursor: grabbing;
  }
  .grip:disabled {
    opacity: 0.35;
    cursor: default;
  }
  .hit {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 14px;
    cursor: pointer;
  }
  .dim .hit {
    cursor: default;
  }
  .tx .link {
    justify-self: start;
    font-size: var(--fs-12);
  }
</style>
