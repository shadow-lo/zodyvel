<script lang="ts">
  // Dock'un sağ tık menüsü (src-tauri/src/dock/menu.rs): açık pencereler, uygulama işleri, uygulamanın kendi görevleri
  // ve son dosyalar. Rust yalnız ad ve kimlik gönderir; seçilen kimlik aynen geri gider.
  import { onDestroy, onMount } from 'svelte';
  import { call } from '../../lib/ipc';
  import { pinLetter } from '../../lib/pins';
  import Pix from './Pix.svelte';
  import { MENU_PIXELS } from './pixel-panel';
  import type { MenuView } from './widgets';

  let { close, demo }: { close: () => Promise<void>; demo?: MenuView } = $props();

  let view = $state<MenuView | null>(null);
  let icon = $state<string | null>(null);
  let list: HTMLElement | undefined = $state();

  const ICONS: Record<string, string> = {
    plus: 'M12 5v14M5 12h14',
    window: 'M4 5h16v14H4zM4 9h16',
    pin: 'M9 4h6l-1 6 3 3H7l3-3zM12 13v7',
    unpin: 'M9 4h6l-1 6 3 3H7l3-3zM12 13v7M4 4l16 16',
    shield: 'M12 4l7 2.5V12c0 4.500-3 7-7 8.500C8 19 5 16.500 5 12V6.500z',
    folder: 'M4 6h6l2 2h8v11H4z',
    list: 'M4 7l1.500 1.500L8 6M4 15l1.500 1.500L8 14M11 7.500h9M11 15.500h9',
    open: 'M8 16L17 7M9.500 7H17v7.500',
    file: 'M7 4h7l4 4v12H7zM14 4v4h4',
    close: 'M5 5l14 14M19 5L5 19',
    end: 'M12 4a8 8 0 1 0 0 16a8 8 0 0 0 0-16M6.500 6.500l11 11',
  };

  onMount(() => {
    if (demo) {
      view = demo;
      icon = demo.icon;
      return;
    }
    void call<MenuView | null>('dock_menu_get').then(v => {
      if (!v) return;
      view = v;
      icon = v.icon;
      if (!v.icon && !v.key.startsWith('tray:')) void call<string | null>('dock_icon', { key: v.key }).then(url => (icon = url ?? null));
    });
  });

  // "Uygulamayı kapat" (src-tauri/src/dock/quit.rs): menü açık kalır, uygulama nazikçe kapanmazsa yerinde soru çıkar.
  const QUIT = 'tray-quit|';
  let quit = $state<'' | 'wait' | 'ask' | 'force' | 'stuck'>('');
  let gone = false;
  onDestroy(() => (gone = true));

  const leave = () => close().then(() => call('dock_flyout_hide'));
  async function quitApp(force: boolean) {
    const id = view?.sections.flatMap(s => s.rows).find(r => r.id.startsWith(QUIT))?.id.slice(QUIT.length);
    if (!id || quit === 'wait' || quit === 'force') return;
    quit = force ? 'force' : 'wait';
    const closed = await call<boolean>('dock_tray_quit', { id, force });
    if (gone) return;
    if (closed) void leave();
    else quit = force ? 'stuck' : 'ask';
  }

  // "Görevi sonlandır" (src-tauri/src/dock/endtask.rs): tek tıkla, sormadan. Menü sonuç gelene kadar açık kalır;
  // uygulama kapanmazsa nedeni yerinde yazar.
  const END = 'end|';
  let ending = $state<'' | 'wait' | 'denied' | 'stuck'>('');
  async function endTask(key: string) {
    if (ending) return;
    ending = 'wait';
    const result = (await call<'ended' | 'denied' | 'stuck'>('dock_end_task', { key })) ?? 'stuck';
    if (gone) return;
    if (result === 'ended') void leave();
    else ending = result;
  }

  async function pick(id: string) {
    if (ending) return;
    if (id.startsWith(QUIT)) return void quitApp(false);
    if (id.startsWith(END)) return void endTask(id.slice(END.length));
    await close();
    void call('dock_menu_pick', { id });
  }
  async function closeWindow(hwnd: number) {
    if (!view) return;
    void call('dock_menu_close', { hwnd });
    const windows = view.windows.filter(w => w.hwnd !== hwnd);
    if (windows.length === 0) return void close().then(() => call('dock_flyout_hide'));
    view = { ...view, windows, note: `${windows.length} pencere açık` };
  }
  // Ok tuşları satırlar arasında gezer (Enter düğmenin kendisi).
  function keys(event: KeyboardEvent) {
    if (event.key !== 'ArrowDown' && event.key !== 'ArrowUp') return;
    event.preventDefault();
    const rows = [...(list?.querySelectorAll<HTMLElement>('.mi') ?? [])];
    if (!rows.length) return;
    const at = rows.indexOf(document.activeElement as HTMLElement);
    const next = event.key === 'ArrowDown' ? (at + 1) % rows.length : (at <= 0 ? rows.length : at) - 1;
    rows[next]!.focus();
  }
</script>

<svelte:window onkeydown={keys} />

{#snippet glyph(name: string, box = 16)}
  <Pix name={MENU_PIXELS[name] ?? 'ne'} {box}><svg viewBox="0 0 24 24" aria-hidden="true"><path d={ICONS[name] ?? ICONS.open} /></svg></Pix>
{/snippet}

{#if view}
  <div class="menu" role="menu" aria-label={view.name} bind:this={list}>
    <div class="mh">
      {#if icon}<img src={icon} alt="" draggable="false" />{:else}<b class="ic">{pinLetter(view.name)}</b>{/if}
      <span><b>{view.name}</b><small>{quit === 'ask' || quit === 'force' || quit === 'stuck' || ending === 'denied' || ending === 'stuck' ? 'Hâlâ açık' : view.note}</small></span>
    </div>
    {#if quit === 'ask' || quit === 'force'}
      <div class="ask" role="alert"><b>{view.name} kapanmadı</b><span>Zorla kapatılsın mı? Kaydedilmemiş iş kaybolabilir.</span></div>
      <div class="two">
        <button type="button" onclick={leave}>Vazgeç</button>
        <button type="button" class="force" disabled={quit === 'force'} onclick={() => quitApp(true)}>{quit === 'force' ? 'Kapatılıyor…' : 'Zorla kapat'}</button>
      </div>
    {:else if quit === 'stuck'}
      <div class="ask" role="alert"><b>{view.name} kapatılamadı</b><span>Yönetici olarak çalışıyor olabilir. Kendi menüsünden çıkmayı dene.</span></div>
      <div class="two one"><button type="button" onclick={leave}>Tamam</button></div>
    {:else if ending === 'denied' || ending === 'stuck'}
      <div class="ask" role="alert"><b>{view.name} sonlandırılamadı</b><span>{ending === 'denied' ? "Yönetici olarak çalışıyor, Zodyvel'in izni yetmiyor. Görev Yöneticisi'nden sonlandırabilirsin." : 'Windows uygulamayı kapatamadı. Biraz sonra yeniden dene.'}</span></div>
      <div class="two one"><button type="button" onclick={leave}>Tamam</button></div>
    {:else}
      {#each view.windows as w (w.hwnd)}
        <div class="win">
          <button type="button" class="mi" role="menuitem" title={w.title} onclick={() => pick(`win|${w.hwnd}`)}>{@render glyph('window')}<span>{w.title}</span></button>
          <button type="button" class="x" title="Pencereyi kapat" aria-label="{w.title}: pencereyi kapat" onclick={() => closeWindow(w.hwnd)}>{@render glyph('close', 12)}</button>
        </div>
      {/each}
      {#each view.sections as section, i (i)}
        {#if i > 0 || view.windows.length > 0}<div class="ln"></div>{/if}
        {#if section.title}<small class="ml">{section.title}</small>{/if}
        {#each section.rows as row (row.id)}
          {@const waiting = (quit === 'wait' && row.id.startsWith(QUIT)) || (ending === 'wait' && row.id.startsWith(END))}
          <button type="button" class="mi" class:bad={row.danger && !waiting} class:waiting aria-disabled={waiting} role="menuitem" title={row.label} onclick={() => pick(row.id)}>{@render glyph(row.icon)}<span>{!waiting ? row.label : ending ? 'Sonlandırılıyor…' : 'Kapanması bekleniyor…'}</span></button>
        {/each}
      {/each}
    {/if}
  </div>
{/if}

<style>
  .mh {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 4px 8px 9px;
  }
  .mh img,
  .mh .ic {
    width: 32px;
    height: 32px;
    flex: none;
  }
  .mh .ic {
    display: grid;
    place-items: center;
    border-radius: 9px;
    background: var(--surface-3);
  }
  .mh span {
    min-width: 0;
  }
  .mh span b {
    display: block;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-size: 14.5px;
  }
  .mh small,
  .ml {
    color: var(--text-3);
    font-size: 12px;
  }
  .ml {
    display: block;
    padding: 2px 9px 4px;
  }
  .mi {
    display: flex;
    align-items: center;
    gap: 10px;
    width: 100%;
    height: 34px;
    padding: 0 9px;
    border-radius: 10px;
    text-align: left;
  }
  .mi:hover,
  .mi:focus-visible {
    background: var(--surface-2);
    outline: none;
  }
  .mi > span {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  svg {
    width: 16px;
    height: 16px;
    flex: none;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.9;
    stroke-linecap: round;
    stroke-linejoin: round;
    color: var(--text-2);
  }
  .bad,
  .bad svg {
    color: var(--red);
  }
  .waiting,
  .waiting:hover {
    background: none;
    color: var(--text-2);
    cursor: default;
  }
  .ask {
    padding: 2px 9px 10px;
  }
  .ask b {
    display: block;
    margin-bottom: 2px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-size: 14px;
  }
  .ask span {
    color: var(--text-2);
    line-height: 1.45;
  }
  .two {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 6px;
  }
  .two.one {
    grid-template-columns: 1fr;
  }
  .two button {
    height: 36px;
    border-radius: 11px;
    background: var(--surface-2);
    font-weight: 600;
  }
  .two button:hover {
    background: var(--surface-3);
  }
  .two button:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 2px;
  }
  .two .force,
  .two .force:hover {
    background: var(--red);
    color: var(--on-red);
  }
  .win {
    display: flex;
    align-items: center;
    margin-bottom: 4px;
    padding-right: 5px;
    border-radius: 10px;
    background: var(--surface);
  }
  .win .mi {
    flex: 1;
    min-width: 0;
  }
  .x {
    width: 26px;
    height: 26px;
    flex: none;
    display: grid;
    place-items: center;
    border-radius: 8px;
  }
  .x svg {
    width: 12px;
    height: 12px;
    stroke-width: 2.4;
  }
  .x:hover,
  .x:hover svg {
    background: var(--red);
    color: var(--on-red);
  }
  .ln {
    height: 1px;
    margin: 7px 4px;
    background: var(--dock-line);
  }
</style>
