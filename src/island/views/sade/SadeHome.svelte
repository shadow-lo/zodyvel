<script lang="ts">
  // Sade › Ana sayfa: AI oturumu ve onay yokken (ya da AI modülü kapalıyken) ilk sekmede durur. Selam, saat ve en çok
  // üç kısayol; kutu yoksa yalnız selam ve "İş ekle". Yalnız depodaki veri okunur, yeni istek ve zamanlayıcı yok.
  import './sade.css';
  import { greeting } from '../../../lib/cockpit';
  import { idleSay } from '../../../lib/glance';
  import { homeTiles } from '../../../lib/sade';
  import { sourceState } from '../../../lib/sources.svelte';
  import { data, type IslandContext } from '../../../lib/store.svelte';
  import Crew from '../../../mascot/Crew.svelte';
  import TabIcon from '../../parts/TabIcon.svelte';
  import type { IslandShell } from '../../shell/shell.svelte';
  import { todoListOn } from '../../../lib/types';

  let { s, ctx }: { s: IslandShell; ctx: IslandContext } = $props();
  const now = $derived(new Date(Math.max(data.minute, Date.now())));
  const m = $derived(data.settings.modules);
  const hello = $derived(greeting(now.getHours(), data.settings.appearance.name));
  const time = $derived(now.toLocaleTimeString('tr-TR', { hour: '2-digit', minute: '2-digit' }));
  const mail = $derived(sourceState('mail'));
  const tiles = $derived(
    homeTiles({
      now,
      events: m.agenda ? (ctx.today?.events ?? null) : null,
      todos: todoListOn(m) ? (ctx.today?.todos ?? null) : null,
      music: ctx.music,
      mail: ctx.tabs.includes('mail') && mail.status === 'ok' ? mail.badge : 0,
      mode: ctx.modeRun ? (ctx.modeDef?.name ?? null) : null,
      battery: ctx.battery,
    }),
  );
  // İş sayısı ve şarkı zaten kutularda yazar; cümle yalnız havayı söyler.
  const say = $derived(ctx.tired ? idleSay({ asleep: false, tired: true, openTodos: 0 }) : 'Her şey sakin.');
  function addTodo() {
    s.addTodo = true;
    s.pick('today');
  }
</script>

<div class="sd">
  {#if tiles.length}
    <div class="hero">
      <Crew who="zody" size={48} />
      <span class="tx"><b class="cut">{hello}</b><span class="say">{say}</span></span>
      <span class="clock">{time}</span>
    </div>
    <div class="tiles">
      {#each tiles as t (t.id)}
        <button class="tile" title={t.value} onclick={() => s.pick(t.go)}>
          <span class="lb"><span class="ico"><TabIcon name={t.icon} /></span><span class="cut">{t.label}</span></span>
          <b class="cut">{t.value}</b>
        </button>
      {/each}
    </div>
  {:else}
    <div class="calm">
      <Crew who="zody" size={96} />
      <span class="tx">
        <b>{hello}</b>
        <span>Bugün için bir şey yazılı değil.</span>
        {#if todoListOn(m)}<button class="btn" onclick={addTodo}>İş ekle</button>{/if}
      </span>
    </div>
  {/if}
</div>

<style>
  .hero {
    display: flex;
    align-items: center;
    gap: 13px;
  }
  .tx {
    flex: 1;
    min-width: 0;
    display: grid;
    gap: 1px;
  }
  .hero b {
    font-size: 17px;
    font-weight: 650;
    line-height: 21px;
  }
  .say {
    font-size: 12.5px;
    line-height: 16px;
    color: var(--text-2);
    display: -webkit-box;
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    overflow: hidden;
  }
  .clock {
    flex: none;
    font-size: 26px;
    font-weight: 650;
    line-height: 1;
    font-variant-numeric: tabular-nums;
    color: var(--text);
  }
  .tiles {
    margin-top: 13px;
    display: grid;
    grid-auto-flow: column;
    grid-auto-columns: minmax(0, 1fr);
    gap: 8px;
  }
  .tile {
    height: 64px;
    min-width: 0;
    padding: 0 12px;
    border-radius: 14px;
    display: flex;
    flex-direction: column;
    justify-content: center;
    gap: 5px;
    text-align: left;
    background: var(--surface);
  }
  .tile:hover {
    background: var(--surface-2);
  }
  .tile b {
    font-size: 13px;
  }
  .lb {
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 11.5px;
    color: var(--text-3);
    font-variant-numeric: tabular-nums;
  }
  .ico,
  .ico :global(svg) {
    flex: none;
    width: 14px;
    height: 14px;
  }
  .calm {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 22px;
  }
  .calm .tx {
    flex: 0 1 auto;
    gap: 4px;
    font-size: 13px;
    color: var(--text-2);
  }
  .calm b {
    font-size: 20px;
    font-weight: 650;
    line-height: 25px;
    overflow-wrap: anywhere;
    display: -webkit-box;
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    overflow: hidden;
  }
  .calm .btn {
    justify-self: start;
    margin-top: 7px;
  }
</style>
