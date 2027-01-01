<script lang="ts">
  // Adadaki sekmeler: hangisi görünsün, hangi sırayla. Liste modüllerden gelir (lib/modules.ts); sekmesi olmayan modül
  // burada yok. Sıra tutamaktan sürükleyerek (fare olaylarıyla; Tauri'nin dosya bırakma dinleyicisi HTML sürükle-bırakı
  // yutar) ya da tutamağa odaklanıp ↑/↓ ile değişir. Kayan satırlar yalnız transform ile (flip).
  import { tick } from 'svelte';
  import { flip } from 'svelte/animate';
  import { MODULES, isOn, moveTab, noAi, ordered, setOn, type ModuleId, type ModuleRow } from '../../lib/modules';
  import { widgetOn } from '../../lib/parts';
  import { data } from '../../lib/store.svelte';
  import Icon from '../Icon.svelte';
  import type { Page } from '../pages';
  import { rowOf } from '../rows';
  import { go, ui, update } from '../state.svelte';
  import Group from '../ui/Group.svelte';
  import WidgetOnly from '../ui/WidgetOnly.svelte';

  /** Hesap isteyen modülün bağlandığı sayfa. */
  const SETUP: Partial<Record<ModuleId, Page>> = { mail: 'mail', github: 'github' };

  const off = $derived(noAi(data.settings));
  const locked = (r: ModuleRow) => off && !!r.ai;
  /** Sürüklerken ekrandaki sıra; bırakınca kaydedilir. */
  let live: ModuleId[] | null = $state(null);
  const rows = $derived(ordered(live ?? data.settings.modules.order).filter(r => r.tabs.length));
  /** Yeri değişmeyen sekmeler: Sabitlenenler hep sonda durur, tutamağı yok. */
  const fixed = MODULES.filter(r => r.id === 'pins');

  // AI kapalıyken Zodyvel köprü olaylarını yok sayar; araçlardaki kayıtlar kalırsa köprü her olayda bir anlığına açılıp
  // kapanır. Kaldırmak kullanıcının seçimi (Yapay zekâ sayfasında önizleme + yedekle), kendiliğinden yapılmaz.
  const names = { claude: 'Claude Code', codex: 'Codex' } as const;
  const hooked = $derived(ui.connections.filter(c => c.installed).map(c => names[c.provider]));

  async function save(order: ModuleId[]): Promise<void> {
    const before = ordered(data.settings.modules.order).map(r => r.id);
    if (order.join() !== before.join()) await update(s => (s.modules.order = order));
  }

  let dragging: ModuleId | null = $state(null);
  let list: HTMLElement | undefined = $state();

  function grab(e: PointerEvent, r: ModuleRow): void {
    if (e.button !== 0 || locked(r)) return;
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
    live = ordered(data.settings.modules.order).map(x => x.id);
    dragging = r.id;
  }

  function drag(e: PointerEvent): void {
    if (!dragging || !live || !list) return;
    // İmlecin üstünde ortası kalan satır sayısı = yeni sıra.
    const to = [...list.querySelectorAll<HTMLElement>('[data-id]')].filter(el => {
      const box = el.getBoundingClientRect();
      return el.dataset.id !== dragging && e.clientY > box.top + box.height / 2;
    }).length;
    const next = moveTab(live, dragging, to);
    if (next.join() !== live.join()) live = next;
  }

  function drop(): void {
    if (live) void save(live);
    live = null;
    dragging = null;
  }

  async function key(e: KeyboardEvent, r: ModuleRow): Promise<void> {
    if (e.key !== 'ArrowUp' && e.key !== 'ArrowDown') return;
    e.preventDefault();
    const grip = e.currentTarget as HTMLElement;
    const at = rows.findIndex(x => x.id === r.id);
    await save(moveTab(data.settings.modules.order, r.id, at + (e.key === 'ArrowUp' ? -1 : 1)));
    await tick();
    // Yer değiştiren satır odağını yitirebilir: ↑/↓ art arda basılabilsin.
    if (document.activeElement === document.body) grip.focus();
  }
</script>

<Group title="Adada göster">
  <div class="tabs" data-row="sekmeler.sekme-sirasi" bind:this={list}>
    <p>Kapalı bir modül adada görünmez, widget'ı çalışmaya devam eder. Widget'ı da kapalıysa hiçbir veri okumaz.</p>
    <p>{rowOf('sekmeler.sekme-sirasi').text}</p>
    {#each rows as r (r.id)}
      {@const setup = r.setup ? SETUP[r.id] : undefined}
      <div class="row tab" class:dim={locked(r)} class:held={dragging === r.id} data-id={r.id} animate:flip={{ duration: 160 }}>
        <button
          type="button"
          class="grip"
          disabled={locked(r)}
          aria-label="{r.title}: sırayı değiştir (↑/↓)"
          title="Sürükle ya da ↑/↓"
          onpointerdown={e => grab(e, r)}
          onpointermove={drag}
          onpointerup={drop}
          onpointercancel={drop}
          onkeydown={e => key(e, r)}><Icon name="grip" size={14} /></button>
        <label class="body">
          <span class="tx">
            <b>{r.title}</b><small>{r.text}</small>
            {#if locked(r)}
              <button type="button" class="link" onclick={() => go('ai', 'ai.yapay-zeka-kullan')}>Yapay zekâ kapalı</button>
            {/if}
            {#if r.id === 'agents' && !data.settings.modules.agents && !widgetOn(data.settings, 'agents') && hooked.length}
              <span class="warn">
                {hooked.join(' ve ')} bağlantısı hâlâ kurulu: her olayda köprü bir anlığına açılıp kapanır. Tamamen durdurmak için
                <button type="button" class="link" onclick={() => go('ai')}>Yapay zekâ sayfasından kaldır</button>.
              </span>
            {/if}
            {#if setup && isOn(data.settings, r.id)}
              <button type="button" class="link" onclick={() => go(setup)}>Hesabı bağla</button>
            {/if}
            <WidgetOnly module={r.id} />
          </span>
          <input
            class="switch"
            type="checkbox"
            role="switch"
            aria-label={r.title}
            disabled={locked(r)}
            checked={isOn(data.settings, r.id)}
            onchange={e => {
              const on = e.currentTarget.checked;
              void update(s => setOn(s, r.id, on));
            }} />
        </label>
      </div>
    {/each}
    {#each fixed as r (r.id)}
      <label class="row tab body fixed">
        <span class="tx"><b>{r.title}</b><small>{r.text}</small></span>
        <input class="switch" type="checkbox" role="switch" aria-label={r.title} checked={isOn(data.settings, r.id)} onchange={e => {
          const on = e.currentTarget.checked;
          void update(s => setOn(s, r.id, on));
        }} />
      </label>
    {/each}
  </div>
</Group>

<style>
  .tabs {
    position: relative;
    border-radius: inherit;
  }
  p {
    margin: 0;
    padding: 12px 18px 4px;
    color: var(--text-3);
    font-size: var(--fs-12-5);
  }
  .row.tab {
    flex-wrap: nowrap;
    gap: 8px;
    padding: 10px 18px 10px 8px;
  }
  /* Tutamağı olmayan satır, yazısı ötekilerle aynı hizada. */
  .row.tab.fixed {
    padding-left: 42px;
  }
  .held {
    z-index: 1;
    border-radius: 12px;
    background: var(--surface);
    box-shadow: 0 6px 18px rgb(0 0 0 / 0.28);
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
  .body {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 14px;
    cursor: pointer;
  }
  .dim .body {
    cursor: default;
  }
  .dim :is(b, small) {
    opacity: 0.45;
  }
</style>
