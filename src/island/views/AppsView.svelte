<script lang="ts">
  // Araçlar › Uygulamalar (sade B, Faz 3): üst çubuktaki uygulama kısayolları buraya taşındı (Kullanıcı,
  // 30.11.2026). Davranış aynı (Faz 2b, Rust apps.rs): tıkla aç (ada kapanır), sağ tık Kaldır / Ayarlarda
  // düzenle, kaldırınca 4 sn "Geri al", "+" ile ekle. Renk yok: simgesi olmayan kısayol gri karede harf.
  import { appIcon, appLetter, isWebApp, launchApp, pickApp, removeApp, restoreApp } from '../../lib/apps.svelte';
  import { data, openSettings } from '../../lib/store.svelte';
  import { MAX_APPS, type AppShortcut } from '../../lib/types';
  import Px from '../parts/Px.svelte';

  let { onlaunch }: { onlaunch?: () => void } = $props();

  const apps = $derived(data.settings.apps ?? []);
  let error = $state<string | null>(null);
  let errorTimer: ReturnType<typeof setTimeout> | undefined;
  function showError(message: string | null) {
    clearTimeout(errorTimer);
    error = message;
    if (message) errorTimer = setTimeout(() => (error = null), 4000);
  }
  async function open(app: AppShortcut) {
    const e = await launchApp(app);
    showError(e);
    if (!e) onlaunch?.();
  }
  let menuApp = $state<AppShortcut | null>(null);
  let undo = $state<{ app: AppShortcut; index: number } | null>(null);
  let undoTimer: ReturnType<typeof setTimeout> | undefined;
  function openMenu(event: MouseEvent, app: AppShortcut) {
    event.preventDefault();
    clearTimeout(undoTimer);
    undo = null;
    menuApp = app;
  }
  function remove(app: AppShortcut) {
    const index = apps.findIndex(a => a.id === app.id);
    removeApp(app.id);
    menuApp = null;
    undo = { app: $state.snapshot(app) as AppShortcut, index };
    clearTimeout(undoTimer);
    undoTimer = setTimeout(() => (undo = null), 4000);
  }
  function undoRemove() {
    if (!undo) return;
    restoreApp(undo.app, undo.index);
    clearTimeout(undoTimer);
    undo = null;
  }
  async function add() {
    showError(await pickApp());
  }
</script>

<div class="body">
  <div class="grid">
    {#each apps as app (app.id)}
      {@const icon = appIcon(app)}
      <button class="app" class:sel={menuApp?.id === app.id} title={app.name} onclick={() => open(app)} oncontextmenu={event => openMenu(event, app)}>
        <span class="ic">
          {#if icon}
            <img src={icon} alt="" draggable="false" />
          {:else if isWebApp(app)}
            <Px name="globe"><svg viewBox="0 0 24 24" aria-hidden="true"><circle cx="12" cy="12" r="8" /><path d="M4 12h16M12 4c2.4 2.4 2.4 13.6 0 16M12 4c-2.4 2.4-2.4 13.6 0 16" /></svg></Px>
          {:else}
            <b>{appLetter(app)}</b>
          {/if}
        </span>
        <span class="nm">{app.name}</span>
      </button>
    {/each}
    {#if apps.length < MAX_APPS}
      <button class="app" title="Uygulama kısayolu ekle (Ayarlar › Görünüm'den site de eklenir)" onclick={add}>
        <span class="ic add"><Px name="plus"><svg viewBox="0 0 24 24" aria-hidden="true"><path d="M12 7v10M7 12h10" /></svg></Px></span>
        <span class="nm">Ekle</span>
      </button>
    {/if}
  </div>
  <p class="foot" role="status">
    {#if error}
      <span class="err">{error}</span>
    {:else if menuApp}
      <b>{menuApp.name}</b>
      <button class="chip danger" onclick={() => menuApp && remove(menuApp)}>Kaldır</button>
      <button class="chip" onclick={() => ((menuApp = null), openSettings())}>Ayarlarda düzenle</button>
      <button class="chip" onclick={() => (menuApp = null)}>Vazgeç</button>
    {:else if undo}
      <b>{undo.app.name}</b> kaldırıldı <button class="chip" onclick={undoRemove}>Geri al</button>
    {:else}
      Tıkla: aç · sağ tık: kaldır ya da düzenle · en çok {MAX_APPS}
    {/if}
  </p>
</div>

<style>
  .body {
    height: calc(100% - var(--bar-h, 36px));
    padding: 6px 24px 12px;
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .grid {
    flex: 1;
    display: flex;
    gap: 14px;
    align-items: center;
  }
  .app {
    width: 96px;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 8px;
    padding: 10px 4px;
    border-radius: 16px;
    color: var(--text-2);
  }
  .app:hover,
  .app.sel {
    background: var(--wa-6);
    color: var(--text);
  }
  .ic {
    width: 52px;
    height: 52px;
    border-radius: 15px;
    display: grid;
    place-items: center;
    background: var(--wa-8);
    color: var(--text);
    overflow: hidden;
  }
  .ic.add {
    background: none;
    box-shadow: inset 0 0 0 1px var(--line-strong);
    color: var(--text-3);
  }
  .ic img {
    width: 34px;
    height: 34px;
  }
  .ic b {
    font-size: 18px;
    font-weight: 650;
  }
  .ic svg {
    width: 22px;
    height: 22px;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.8;
    stroke-linecap: round;
  }
  .nm {
    max-width: 100%;
    font-size: var(--fs-12);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .foot {
    margin: 0;
    min-height: 24px;
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: var(--fs-11-5);
    color: var(--text-3);
  }
  .foot b {
    color: var(--text-2);
  }
  .err {
    color: var(--text-2);
  }
  .chip {
    padding: 3px 10px;
    border-radius: 999px;
    font-size: var(--fs-11);
    color: var(--text-2);
    background: var(--wa-6);
  }
  .chip:hover {
    color: var(--text);
  }
  .chip.danger {
    color: var(--text);
  }
</style>
