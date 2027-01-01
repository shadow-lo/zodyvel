<script lang="ts">
  // Limit kartları (AI aracı durum satırı köprüsü, iki hesap), limit yenilenince devam ve kullanım özeti.
  // AI aracının ayar dosyası yalnız önizleme ve "Uygula" ile değişir.
  import { onMount } from 'svelte';
  import { call, callOrThrow, inTauri } from '../../lib/ipc';
  import { data } from '../../lib/store.svelte';
  import type { Features, SetupPreview, StatusInspection } from '../../lib/types';
  import { go, update } from '../state.svelte';
  import FilePreview from '../ui/FilePreview.svelte';
  import Group from '../ui/Group.svelte';
  import ModuleSwitch from '../ui/ModuleSwitch.svelte';
  import Row from '../ui/Row.svelte';
  import Seg from '../ui/Seg.svelte';

  const LIMIT_MODES: readonly { id: Features['limitResume']; name: string }[] = [
    { id: 'off', name: 'Kapalı' },
    { id: 'ask', name: 'Sor' },
    { id: 'auto', name: 'Otomatik' },
  ];

  const f = $derived(data.settings.features);
  const lp = $derived(data.settings.limits ?? { first: '', second: '', secondDir: '' });
  const classic = $derived(data.settings.appearance.look !== 'new');
  const set = <K extends keyof Features>(key: K, value: Features[K]) => void update(s => (s.features[key] = value));

  let status = $state<StatusInspection | null>(null);
  /** 2. hesap: ayrı AI aracı klasörü, aynı köprü. */
  let status2 = $state<StatusInspection | null>(null);
  let preview = $state<SetupPreview | null>(null);
  /** Önizlemenin ve sonucun hedefi: '' varsayılan klasör, değilse 2. hesabın klasörü. */
  let target = $state('');
  let busy = $state(false);
  let error = $state<string | null>(null);
  let notice = $state<string | null>(null);
  let dirDraft = $state('');
  $effect(() => {
    dirDraft = lp.secondDir;
  });

  const inspect = async () => {
    status = inTauri ? ((await call<StatusInspection>('statusline_inspect')) ?? null) : null;
  };
  async function inspectSecond() {
    status2 = inTauri && lp.secondDir ? ((await call<StatusInspection>('statusline_inspect', { dir: lp.secondDir })) ?? null) : null;
  }
  onMount(() => {
    void inspect();
    void inspectSecond();
  });

  const setLimits = (key: 'first' | 'second' | 'secondDir', value: string) =>
    update(s => (s.limits = { ...(s.limits ?? { first: '', second: '', secondDir: '' }), [key]: value.trim() }));

  function clear() {
    preview = null;
    error = notice = null;
    target = '';
  }

  async function saveDir() {
    if (dirDraft.trim() === lp.secondDir) return;
    clear();
    await setLimits('secondDir', dirDraft);
    await inspectSecond();
  }

  async function prepare(action: 'install' | 'remove', dir = '') {
    busy = true;
    clear();
    target = dir;
    try {
      preview = await callOrThrow<SetupPreview>('statusline_prepare', dir ? { action, dir } : { action });
    } catch (e) {
      error = String(e);
    } finally {
      busy = false;
    }
  }

  async function apply() {
    if (!preview) return;
    busy = true;
    error = null;
    try {
      await callOrThrow('connections_apply', { id: preview.id });
      await inspect();
      await inspectSecond();
      const done = target ? status2 : status;
      notice = done?.installed
        ? 'Kaydedildi. Claude Code değişikliği kendiliğinden algılar; limit, oturumdaki ilk yanıttan sonra görünür.'
        : 'Durum satırı eski hâline döndü.';
      preview = null;
    } catch (e) {
      error = String(e);
    } finally {
      busy = false;
    }
  }

  function toggleLimit(on: boolean) {
    set('planLimit', on);
    clear();
    // Açılınca köprü kurulu değilse önizleme hemen gösterilir.
    if (on && status && !status.installed && !status.error) void prepare('install');
  }
</script>

{#snippet outcome()}
  {#if error}<span class="err">{error}</span>{/if}
  {#if notice}<small>{notice}</small>{/if}
{/snippet}

{#snippet change()}
  {#if preview}
    <div class="sub">
      <FilePreview
        {preview}
        title={`${preview.path} dosyasında şu değişiklikler yapılacak${target ? ' (2. hesap)' : ''}:`}
        {busy}
        onapply={apply}
        oncancel={() => (preview = null)}
      />
    </div>
  {/if}
{/snippet}

<Group>
  <Row id="limit.claude-limit-kartlari" checked={f.planLimit} onchange={toggleLimit}>
    {#snippet below()}
      {#if f.planLimit && classic}
        <span class="warn">Yalnız Yeni görünümde. <button class="link" onclick={() => go('gorunum')}>Görünüm</button></span>
      {/if}
    {/snippet}
  </Row>
  {#if status && (f.planLimit || status.installed || (preview && !target))}
    <Row id="limit.durum-satiri-baglantisi">
      {#snippet below()}
        {#if status?.error}<span class="err">{status.path}: {status.error}</span>
        {:else if f.planLimit && status?.installed}
          {#if status.original}<small>Kendi durum satırın da çalışıyor: <code class="mono">{status.original}</code></small>{/if}
        {:else if f.planLimit}<span class="warn">Claude Code'a bağlı değil; kartlar boş kalır.</span>
        {:else if status?.installed}<span class="warn">Özellik kapalı ama durum satırı köprüsü hâlâ kurulu.</span>{/if}
        {#if !target}{@render outcome()}{/if}
      {/snippet}
      {#if !status.error}
        {#if f.planLimit && status.installed}<span class="pill ok">Bağlı</span>
        {:else if preview && !target}<!-- Düğmeler önizlemede. -->
        {:else if f.planLimit}<button class="btn primary" disabled={busy || !status.hookReady} onclick={() => prepare('install')}>Bağla…</button>
        {:else if status.installed}<button class="btn" disabled={busy} onclick={() => prepare('remove')}>Durum satırını geri al…</button>{/if}
      {/if}
    </Row>
    {#if !target}{@render change()}{/if}
  {:else if !target && (error || notice)}
    <div class="sub">{@render outcome()}</div>
  {/if}
  {#if f.planLimit}
    <Row id="limit.1-kart-adi">
      <input class="tf" type="text" maxlength="24" placeholder="ör. İş" aria-label="1. kart adı" value={lp.first} onchange={e => setLimits('first', e.currentTarget.value)} />
    </Row>
    <Row id="limit.2-kart-adi">
      <input class="tf" type="text" maxlength="24" placeholder="ör. Kişisel" aria-label="2. kart adı" value={lp.second} onchange={e => setLimits('second', e.currentTarget.value)} />
    </Row>
    <Row id="limit.2-hesabin-klasoru">
      {#snippet below()}
        {#if status2?.error}<span class="err">{status2.error}</span>{/if}
        {#if target}{@render outcome()}{/if}
      {/snippet}
      <input class="tf" type="text" maxlength="400" placeholder="C:\Users\sen\.claude-kisisel" aria-label="2. hesabın Claude Code klasörü" bind:value={dirDraft} onchange={saveDir} />
      {#if status2?.installed}<span class="pill ok">Bağlı</span>
      {:else if lp.secondDir && !(preview && target)}<button class="btn" disabled={busy || !status2 || !!status2.error || !status2.hookReady} onclick={() => prepare('install', lp.secondDir)}>Bağla…</button>{/if}
    </Row>
    {#if target}{@render change()}{/if}
  {/if}
  <Row id="limit.limit-yenilenince-devam">
    <Seg label="Limit yenilenince" options={LIMIT_MODES} value={f.limitResume} onpick={v => set('limitResume', v)} />
  </Row>
</Group>

<Group>
  <ModuleSwitch id="limit.kullanim-ve-maliyet-ozeti" module="usage" />
  {#if f.usage}
    <Row id="limit.pazartesi-haftalik-ozet" checked={f.weeklyRecap} onchange={v => set('weeklyRecap', v)} />
  {/if}
</Group>

<style>
  code {
    font-size: var(--fs-11);
    overflow-wrap: anywhere;
  }
</style>
