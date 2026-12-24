<script lang="ts">
  // Tepsi taşma menüsü (D6, design/dock-tepsi-widget.html bölüm 1): Windows'ta gizli tutulan tepsi simgeleri, 3
  // sütun. Sol tık uygulamayı öne getirir ya da açar, sağ tık kısa menü açar. Paneli Rust kapatır: önce kapansaydı
  // Zodyvel ön plan hakkını yitirir, Windows uygulamayı öne getirmezdi.
  import { onMount } from 'svelte';
  import { call } from '../../lib/ipc';
  import { pinLetter } from '../../lib/pins';
  import { splitTray, type TrayItem, type TrayList } from '../tray';

  let hidden = $state<TrayItem[]>([]);

  onMount(() => {
    void call<TrayList>('dock_tray_list', { since: null }).then(r => {
      if (r?.items) hidden = splitTray(r.items).hidden;
    });
  });

  function press(t: TrayItem, right: boolean, event?: MouseEvent) {
    event?.preventDefault();
    // Sağ tık: kendi kısa menümüz bu panelin yerinde açılır (tray.rs own_menu).
    void call('dock_tray_click', { id: t.id, right });
  }
</script>

<div class="grid" role="toolbar" aria-label="Gizli simgeler">
  {#each hidden as t (t.id)}
    <button
      class="t"
      title={t.label}
      aria-label={t.label}
      onclick={() => press(t, false)}
      oncontextmenu={e => press(t, true, e)}
    >
      {#if t.icon}
        <img src={t.icon} alt="" draggable="false" />
      {:else}
        <b>{pinLetter(t.label)}</b>
      {/if}
    </button>
  {/each}
</div>

<style>
  .grid {
    display: grid;
    grid-template-columns: repeat(3, 30px);
    gap: 2px;
  }
  .t {
    width: 30px;
    height: 30px;
    display: grid;
    place-items: center;
    border-radius: 8px;
    color: var(--text-2);
    transition: background var(--t-fast);
  }
  .t:hover {
    background: var(--surface-2);
    color: var(--text);
  }
  .t img {
    width: 16px;
    height: 16px;
    pointer-events: none;
  }
  .t b {
    font-size: 11px;
  }
</style>
