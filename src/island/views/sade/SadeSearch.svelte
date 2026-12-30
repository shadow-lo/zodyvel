<script lang="ts">
  // Sade › Ara: arama çubuğunun (views/SearchScene.svelte) aynı kaynakları, iki sonuçla. Dizinler ekran kapanınca
  // Rust'ta bırakılır; klavye odağı yalnız ekran açıkken istenir.
  import './sade.css';
  import { onDestroy, onMount, tick, untrack } from 'svelte';
  import { copyText, formatResult } from '../../../lib/calc';
  import { call, inTauri } from '../../../lib/ipc';
  import { quickResults, soon, type QuickItem, type QuickSources, type WinSetting } from '../../../lib/quick';
  import { runQuick } from '../../../lib/quick-run';
  import { data, startTyping } from '../../../lib/store.svelte';
  import { PAGES } from '../../../settings/pages';
  import type { IslandShell } from '../../shell/shell.svelte';

  let { s }: { s: IslandShell } = $props();
  const ROWS = 2;
  let query = $state('');
  let sel = $state(0);
  let note = $state<string | null>(null);
  let box = $state<HTMLInputElement>();
  let apps = $state.raw<QuickSources['apps']>([]);
  let windows = $state.raw<WinSetting[]>([]);
  let icons = $state<Record<string, string | null>>({});
  const settings = [...PAGES.map(p => ({ id: p.id as string, name: p.name })), { id: 'genel', name: 'Zodyvel ayarları' }];
  const result = $derived(quickResults(query, { apps, shortcuts: (data.settings.apps ?? []).map(a => ({ id: a.id, name: a.name })), settings, windows }, ROWS));
  const items = $derived(result.items.slice(0, ROWS));

  let appsLoad: Promise<void> = Promise.resolve();
  let windowsLoad: Promise<void> | null = null;
  function needWindows(): Promise<void> {
    if (!inTauri) return Promise.resolve();
    return (windowsLoad ??= call<WinSetting[]>('launcher_settings').then(list => void (windows = list ?? [])));
  }
  onMount(() => {
    startTyping();
    void tick().then(() => box?.focus());
    if (inTauri) appsLoad = call<QuickSources['apps']>('launcher_apps').then(list => void (apps = list ?? []));
  });
  onDestroy(() => {
    if (inTauri) void call('launcher_release');
  });
  $effect(() => {
    if (query.trim()) void needWindows();
    sel = 0;
    note = null;
  });
  $effect(() => {
    const want = items.filter(it => it.kind === 'app' || it.kind === 'shortcut');
    untrack(() => {
      for (const it of want) {
        if (it.id in icons) continue;
        icons[it.id] = null;
        void call<string | null>(it.kind === 'app' ? 'launcher_icon' : 'apps_icon', { id: it.id }).then(url => {
          if (url) icons[it.id] = url;
        });
      }
    });
  });

  async function run(it: QuickItem) {
    try {
      await runQuick(it);
      s.send({ type: 'outside' });
    } catch (error) {
      note = typeof error === 'string' ? error : 'Açılamadı.';
    }
  }
  /** Listeler daha gelmediyse kısaca beklenir: hızlı yazılan uygulama adı tarayıcıda aranmasın. */
  async function enter() {
    const text = query;
    if (result.calc !== null) {
      try {
        await navigator.clipboard.writeText(copyText(result.calc));
        s.back();
      } catch {
        note = 'Panoya kopyalanamadı.';
      }
      return;
    }
    if (items[sel]?.kind === 'web' && sel === 0) {
      await soon(Promise.all([appsLoad, needWindows()]).then(() => {}));
      await tick();
    }
    const it = items[sel];
    if (it && text === query) void run(it);
  }
  function onkeydown(e: KeyboardEvent) {
    if (e.isComposing) return;
    if (e.key === 'Escape') s.back();
    else if (e.key === 'Enter') void enter();
    else if ((e.key === 'ArrowDown' || e.key === 'ArrowUp') && items.length) sel = (sel + (e.key === 'ArrowDown' ? 1 : items.length - 1)) % items.length;
    else return;
    e.preventDefault();
  }
  const glyph = (it: QuickItem) => (it.kind === 'setting' || it.kind === 'winset' ? '⚙' : it.kind === 'web' || it.kind === 'url' ? '↗' : it.title.slice(0, 1).toLocaleUpperCase('tr'));
</script>

{#snippet row(icon: string | null, sign: string, title: string, sub: string, on: boolean, go: () => void, over?: () => void)}
  <button class="li" class:sel={on} onmouseenter={over} onclick={go}>
    <span class="box32">{#if icon}<img src={icon} alt="" />{:else}{sign}{/if}</span>
    <span class="tx"><b class="cut">{title}</b><span class="cut sub">{sub}</span></span>
    {#if on}<kbd class="t">Enter</kbd>{/if}
  </button>
{/snippet}

<div class="sd">
  <div class="write">
    <svg viewBox="0 0 24 24" aria-hidden="true"><circle cx="11" cy="11" r="6.6" /><path d="m16 16 4.2 4.2" /></svg>
    <input class="in" bind:this={box} bind:value={query} maxlength="500" placeholder="Ara, hesapla, uygulama aç…" aria-label="Ara" autocomplete="off" spellcheck="false" {onkeydown} onfocus={startTyping} />
  </div>
  <div class="out">
    {#if note}
      <p class="none err">{note}</p>
    {:else if result.calc !== null}
      {@render row(null, '=', formatResult(result.calc), 'Sonucu kopyala', true, () => void enter())}
    {:else}
      {#each items as it, i (`${it.kind}:${it.id}`)}
        {@render row(icons[it.id] ?? null, glyph(it), it.title, it.hint, i === sel, () => void run(it), () => (sel = i))}
      {/each}
    {/if}
  </div>
</div>

<style>
  .out {
    height: 86px;
    margin-top: 8px;
  }
  .out .li {
    height: 42px;
  }
  .out .li + .li {
    margin-top: 2px;
  }
  .write svg {
    flex: none;
    width: 18px;
    height: 18px;
    fill: none;
    stroke: currentColor;
    stroke-width: 2;
    stroke-linecap: round;
  }
  .box32 img {
    width: 22px;
    height: 22px;
  }
  kbd {
    padding: 2px 7px;
    border-radius: 6px;
    font-family: inherit;
    color: var(--text-2);
    background: var(--surface-3);
  }
</style>
