<script lang="ts">
  // Arama çubuğu (F6, eskiz design/sade-B-arama-cubugu.html): adada tek çubuk, iki hâl.
  // Ara: hesap (calc.ts, eval yok), uygulamalar + Zodyvel kısayolları + Zodyvel ayar sayfaları + Windows ayarları
  // (quick.ts), hiçbiri değilse Enter tarayıcının kendi motoruyla arar. Tab: Zody hâli; metin mevcut sohbet
  // yoluna (chat.svelte say) gider, riskli eylem bugünkü gibi onay kartı ister.
  // Ada normalde odak almaz: çubuk açılınca klavyeyi ister, kapanınca Rust odağı önceki pencereye verir.
  // Hareket yok (yalnız seçim rengi). Dizinler kapanınca Rust'ta bırakılır.
  import { onDestroy, onMount, tick, untrack } from 'svelte';
  import { copyText, formatResult } from '../../lib/calc';
  import { chat, decide, say } from '../../lib/chat.svelte';
  import JobStartCard from '../parts/JobStartCard.svelte';
  import ChatExtras from '../parts/ChatExtras.svelte';
  import MergeStartCard from '../parts/MergeStartCard.svelte';
  import { call, inTauri } from '../../lib/ipc';
  import { quickResults, soon, type QuickItem, type QuickSources, type WinSetting } from '../../lib/quick';
  import { runQuick } from '../../lib/quick-run';
  import { data, startTyping } from '../../lib/store.svelte';
  import { PAGES } from '../../settings/pages';

  interface Props {
    /** Çubuğu kapat (Esc, seçimden sonra). */
    onclose: () => void;
    /** Doğal yükseklik (px): ada boyu buna göre. */
    onsize: (h: number) => void;
  }
  let { onclose, onsize }: Props = $props();

  const MAX_H = 410;

  let mode = $state<'search' | 'zody'>('search');
  let query = $state('');
  let sel = $state(0);
  let note = $state<string | null>(null);
  let box = $state<HTMLInputElement>();
  let height = $state(0);
  let apps = $state<QuickSources['apps']>([]);
  let windows = $state.raw<WinSetting[]>([]);
  let icons = $state<Record<string, string | null>>({});
  // Zody hâlinde yalnız bu çubukta başlayan konuşma görünür.
  let since = $state(Number.MAX_SAFE_INTEGER);

  const settings = [...PAGES.map(p => ({ id: p.id as string, name: p.name })), { id: 'genel', name: 'Zodyvel ayarları' }];
  const result = $derived(
    quickResults(query, { apps, shortcuts: (data.settings.apps ?? []).map(a => ({ id: a.id, name: a.name })), settings, windows }),
  );
  const items = $derived(mode === 'search' ? result.items : []);
  const zodyMessages = $derived(mode === 'zody' ? chat.messages.filter(m => m.id >= since).slice(-3) : []);
  const keyName = $derived(data.settings.shortcuts.stop);

  $effect(() => {
    void query;
    sel = 0;
    note = null;
  });
  $effect(() => onsize(Math.min(MAX_H, Math.max(56, Math.ceil(height)))));

  // Görünen uygulama/kısayol satırlarının simgesi (yalnız istenince; bileşen kapanınca bırakılır).
  $effect(() => {
    const want = items.filter(it => it.kind === 'app' || it.kind === 'shortcut');
    untrack(() => {
      for (const it of want) {
        if (it.id in icons) continue;
        icons[it.id] = null;
        const cmd = it.kind === 'app' ? 'launcher_icon' : 'apps_icon';
        void call<string | null>(cmd, { id: it.id }).then(url => {
          if (url) icons[it.id] = url;
        });
      }
    });
  });

  onMount(() => {
    startTyping();
    void tick().then(() => box?.focus());
    if (inTauri) appsLoad = call<QuickSources['apps']>('launcher_apps').then(list => void (apps = list ?? []));
  });
  // Uygulamalar açılışta, Windows ayarları ilk yazılan harfle istenir.
  let appsLoad: Promise<void> = Promise.resolve();
  let windowsLoad: Promise<void> | null = null;
  $effect(() => {
    if (mode === 'search' && query.trim()) void needWindows();
  });
  function needWindows(): Promise<void> {
    if (!inTauri) return Promise.resolve();
    return (windowsLoad ??= call<WinSetting[]>('launcher_settings').then(list => void (windows = list ?? [])));
  }

  onDestroy(() => {
    if (inTauri) void call('launcher_release');
  });

  function fail(error: unknown, fallback: string) {
    note = typeof error === 'string' ? error : fallback;
  }

  async function run(it: QuickItem) {
    try {
      await runQuick(it);
      onclose();
    } catch (error) {
      fail(error, 'Açılamadı.');
    }
  }

  /** Listeler daha gelmediyse kısaca beklenir: hızlı yazılan uygulama ya da ayar adı tarayıcıda aranmasın. */
  async function enter() {
    const text = query;
    if (items[sel]?.kind === 'web' && sel === 0) {
      await soon(Promise.all([appsLoad, needWindows()]).then(() => {}));
      await tick();
    }
    const it = items[sel];
    if (it && text === query) void run(it);
  }

  async function copy(v: number) {
    try {
      await navigator.clipboard.writeText(copyText(v));
      onclose();
    } catch {
      note = 'Panoya kopyalanamadı.';
    }
  }

  async function ask() {
    const text = query.trim();
    if (!text || chat.busy) return;
    if (since === Number.MAX_SAFE_INTEGER) since = (chat.messages.at(-1)?.id ?? 0) + 1;
    query = '';
    await say(text);
    await tick();
    box?.focus();
  }

  function swap() {
    mode = mode === 'search' ? 'zody' : 'search';
    note = null;
    box?.focus();
  }

  function onkeydown(e: KeyboardEvent) {
    if (e.isComposing) return;
    if (e.key === 'Escape') {
      e.preventDefault();
      onclose();
    } else if (e.key === 'Tab') {
      e.preventDefault();
      swap();
    } else if (mode === 'search' && (e.key === 'ArrowDown' || e.key === 'ArrowUp') && items.length) {
      e.preventDefault();
      sel = (sel + (e.key === 'ArrowDown' ? 1 : items.length - 1)) % items.length;
    } else if (e.key === 'Enter') {
      e.preventDefault();
      if (mode === 'zody') return void ask();
      if (result.calc !== null) return void copy(result.calc);
      void enter();
    }
  }

  const glyph = (it: QuickItem) => (it.kind === 'setting' || it.kind === 'winset' ? '⚙' : it.kind === 'web' || it.kind === 'url' ? '↗' : it.title.slice(0, 1).toLocaleUpperCase('tr'));
  const cardText = { waiting: '', allowed: 'Onaylandı', denied: 'Vazgeçildi', expired: 'Süresi doldu', failed: 'Olmadı' } as const;
</script>

<div class="bar" class:zody={mode === 'zody'} class:busy={mode === 'zody' && chat.busy} bind:clientHeight={height}>
  <div class="in">
    <span class="eyes" aria-hidden="true"><i></i><i></i></span>
    <input
      bind:this={box}
      bind:value={query}
      {onkeydown}
      onfocus={startTyping}
      maxlength="500"
      spellcheck="false"
      autocomplete="off"
      placeholder={mode === 'zody' ? "Zody'ye sor ya da iste…" : 'Ara, hesapla, uygulama aç…'}
      aria-label={mode === 'zody' ? "Zody'ye sor" : 'Ara'}
    />
    {#if mode === 'search' && result.calc !== null}
      <span class="res">= {formatResult(result.calc)}</span>
    {:else if mode === 'zody'}
      <span class="chip">Zody</span>
    {/if}
  </div>
  {#if mode === 'zody' && chat.busy}<div class="under" aria-hidden="true"></div>{/if}

  {#if items.length}
    <ul class="list" role="listbox" aria-label="Sonuçlar">
      {#each items as it, i (`${it.kind}:${it.id}`)}
        <li role="option" aria-selected={i === sel}>
          <button class="it" class:sel={i === sel} onmouseenter={() => (sel = i)} onclick={() => run(it)}>
            <span class="ic">
              {#if icons[it.id]}<img src={icons[it.id]} alt="" />{:else}{glyph(it)}{/if}
            </span>
            <b>{it.title}</b><small>{it.hint}</small>
            {#if i === sel}<span class="k">Enter</span>{/if}
          </button>
        </li>
      {/each}
    </ul>
  {/if}

  {#if zodyMessages.length}
    <div class="ans" aria-live="polite">
      {#each zodyMessages as m (m.id)}
        <p class:me={m.from === 'me'} data-tone={m.tone}>{m.text}</p>
        {#if m.job}<JobStartCard messageId={m.id} card={m.job} />{/if}
        {#if m.merge}<MergeStartCard messageId={m.id} card={m.merge} />{/if}
        {#if m.lines || m.todo || m.save || m.watch}<ChatExtras {m} />{/if}
        {#if m.card}
          <div class="card">
            <span class="ic warn">!</span>
            <span class="ct"><b>{m.card.summary}</b><small>{m.card.state === 'waiting' ? 'Onay gerekir · 2 dk içinde' : cardText[m.card.state]}</small></span>
            {#if m.card.state === 'waiting'}
              <button class="no" onclick={() => m.card && decide(m.card, false)}>Vazgeç</button>
              <button class="yes" onclick={() => m.card && decide(m.card, true)}>Onayla</button>
            {/if}
          </div>
        {/if}
      {/each}
    </div>
  {/if}

  <div class="foot">
    {#if note}
      <span class="err">{note}</span>
    {:else if mode === 'zody'}
      <span><kbd>Enter</kbd> gönder</span><span><kbd>Tab</kbd> Ara'ya dön</span>
      {#if keyName}<span><kbd>{keyName}</kbd> durdur</span>{/if}
    {:else if result.calc !== null}
      <span><kbd>Enter</kbd> sonucu kopyala</span><span><kbd>Tab</kbd> Zody'ye sor</span><span><kbd>Esc</kbd> kapat</span>
    {:else}
      <span><kbd>↑↓</kbd> seç</span><span><kbd>Enter</kbd> aç</span><span><kbd>Tab</kbd> Zody'ye sor</span><span><kbd>Esc</kbd> kapat</span>
    {/if}
  </div>
</div>

<style>
  .bar {
    display: flex;
    flex-direction: column;
    /* Zody hâlinde göz rengi (yalnız bu bileşende; tema jetonlarına dokunmaz). */
    --eye-ai: var(--teal, #6fe3cf);
  }
  .in {
    display: flex;
    align-items: center;
    gap: 11px;
    min-height: 46px;
    padding: 0 16px;
  }
  .eyes {
    display: flex;
    gap: 4px;
    flex: none;
  }
  .eyes i {
    width: 6px;
    height: 11px;
    border-radius: 3px;
    background: var(--text);
    /* Yalnız Tab geçişinde bir kez; boşta hareket yok. */
    transition: background-color 180ms ease;
  }
  .zody .eyes i {
    background: var(--eye-ai);
  }
  .zody.busy .eyes i {
    background: var(--st-working);
  }
  input {
    flex: 1;
    min-width: 0;
    background: none;
    border: 0;
    outline: none;
    color: var(--text);
    font: inherit;
    font-size: calc(var(--fs-xl) * 0.88);
  }
  input::placeholder {
    color: var(--text-3);
  }
  .res {
    flex: none;
    font-size: 18px;
    font-weight: 600;
    color: var(--text);
    font-variant-numeric: tabular-nums;
  }
  .chip {
    flex: none;
    font-size: var(--fs-11);
    color: var(--text-3);
    border: 1px solid var(--line);
    border-radius: 999px;
    padding: 2px 9px;
  }
  .under {
    height: 2px;
    background: var(--st-working);
  }
  .list {
    list-style: none;
    margin: 0;
    padding: 6px;
    border-top: 1px solid var(--line);
  }
  .it {
    width: 100%;
    display: flex;
    align-items: center;
    gap: 11px;
    height: 36px;
    padding: 0 11px;
    border-radius: 11px;
    text-align: left;
    color: var(--text);
  }
  .it.sel {
    background: var(--wa-7);
  }
  .ic {
    width: 21px;
    height: 21px;
    flex: none;
    display: grid;
    place-items: center;
    border-radius: 7px;
    background: var(--surface-2);
    font-size: var(--fs-12);
    color: var(--text-2);
    overflow: hidden;
  }
  .ic img {
    width: 18px;
    height: 18px;
  }
  .it b {
    font-weight: 500;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .it small {
    flex: none;
    max-width: 45%;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    color: var(--text-3);
  }
  .k {
    margin-left: auto;
    flex: none;
    font-size: var(--fs-11);
    color: var(--text-3);
  }
  .ans {
    padding: 4px 16px 11px;
    border-top: 1px solid var(--line);
  }
  .ans p {
    margin: 8px 0 0;
    color: var(--text);
    font-size: var(--fs-13);
    line-height: 1.45;
    max-height: 120px;
    overflow: auto;
    white-space: pre-wrap;
  }
  .ans p.me {
    color: var(--text-3);
  }
  .ans p[data-tone='error'] {
    color: var(--st-error, var(--text));
  }
  .card {
    margin-top: 8px;
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 8px 10px;
    border: 1px solid var(--line);
    border-radius: 12px;
  }
  .ic.warn {
    color: var(--st-approval);
  }
  .ct {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
  }
  .ct small {
    color: var(--text-3);
  }
  .card button {
    flex: none;
    height: 26px;
    padding: 0 12px;
    border-radius: 999px;
    font-size: var(--fs-12);
    border: 1px solid var(--line);
    color: var(--text-2);
  }
  .card .yes {
    background: var(--text);
    border-color: var(--text);
    color: var(--bg, #101119);
    font-weight: 600;
  }
  .foot {
    display: flex;
    gap: 14px;
    padding: 6px 16px;
    border-top: 1px solid var(--line);
    font-size: var(--fs-11);
    color: var(--text-3);
  }
  kbd {
    font: inherit;
    padding: 0 5px;
    border: 1px solid var(--line);
    border-radius: 5px;
    color: var(--text-2);
  }
  .err {
    color: var(--text-2);
  }
  @media (prefers-reduced-motion: reduce) {
    .eyes i {
      transition: none;
    }
  }
</style>
