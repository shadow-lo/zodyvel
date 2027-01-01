<script lang="ts">
  // Yapay zekâ: ana anahtar, AI aracı ve Codex bağlantısı, alt sayfalar, oturum ayarları.
  // Hiçbir dosya önizleme ve açık onay olmadan değiştirilmez.
  import { onMount } from 'svelte';
  import { since } from '../../lib/format';
  import { call, callOrThrow, inTauri, on } from '../../lib/ipc';
  import { isOn, noAi, setNoAi, setOn } from '../../lib/modules';
  import { widgetOn } from '../../lib/parts';
  import { data } from '../../lib/store.svelte';
  import type { AgentsSnapshot, ConnectionMode, Features, Inspection, SetupPreview } from '../../lib/types';
  import { go, refreshConnections, ui, update } from '../state.svelte';
  import FilePreview from '../ui/FilePreview.svelte';
  import Group from '../ui/Group.svelte';
  import More from '../ui/More.svelte';
  import Row from '../ui/Row.svelte';
  import WidgetOnly from '../ui/WidgetOnly.svelte';
  import Seg from '../ui/Seg.svelte';

  const TOOLS = [
    { provider: 'claude', row: 'ai.claude-code', name: 'Claude Code' },
    { provider: 'codex', row: 'ai.codex', name: 'Codex' },
  ] as const;
  type Tool = (typeof TOOLS)[number]['provider'];
  const MODES: readonly { id: ConnectionMode; name: string }[] = [
    { id: 'interactive', name: 'Adadan onayla' },
    { id: 'observe', name: 'Yalnız izle' },
  ];

  const f = $derived(data.settings.features);
  const off = $derived(noAi(data.settings));
  const agentsOn = $derived(isOn(data.settings, 'agents'));
  const classic = $derived(data.settings.appearance.look !== 'new');
  const set = <K extends keyof Features>(key: K, value: Features[K]) => void update(s => (s.features[key] = value));

  // Sistem pili yoksa (masaüstü) "Pildeyken de" hiç çizilmez.
  let hasBattery = $state(!inTauri);

  const itemOf = (p: Tool): Inspection | undefined => ui.connections.find(c => c.provider === p);
  // Yapay zekâ kapalıyken yalnız kurulu (ya da okunamayan) bağlantı görünür: kaldırılabilsin.
  const tools = $derived(TOOLS.filter(t => !off || itemOf(t.provider)?.installed || itemOf(t.provider)?.error));
  // Oturumlar gizliyken köprü olayları yok sayılır ama köprü yine her olayda açılıp kapanır.
  // Kaldırmak kullanıcının seçimi, kendiliğinden yapılmaz.
  const hooked = $derived(TOOLS.filter(t => itemOf(t.provider)?.installed).map(t => t.name));

  let modes = $state<Record<Tool, ConnectionMode>>({ claude: 'interactive', codex: 'interactive' });
  let legacy = $state<Record<Tool, boolean>>({ claude: true, codex: true });
  /** Altı açık olan araç. */
  let opened = $state<Tool | null>(null);
  let preview = $state<SetupPreview | null>(null);
  let action: 'install' | 'remove' = 'install';
  let busy = $state(false);
  let result = $state<{ provider: Tool; ok: boolean; text: string } | null>(null);
  let now = $state(Date.now());

  $effect(() => {
    for (const t of TOOLS) {
      const mode = itemOf(t.provider)?.mode;
      if (mode) modes[t.provider] = mode;
    }
  });

  // "Son olay: 3 dk önce" yalnız satırın altı açıkken ilerler.
  $effect(() => {
    if (!opened) return;
    now = Date.now();
    const timer = setInterval(() => (now = Date.now()), 30_000);
    return () => clearInterval(timer);
  });

  function stateText(item: Inspection | undefined): string {
    if (!item) return 'Bakılıyor…';
    if (!item.installed) return 'Henüz bağlı değil';
    return item.mode === 'interactive' ? 'Bağlı, onayı adadan veriyorsun' : 'Bağlı, yalnız izleniyor';
  }

  function toggleOpen(p: Tool) {
    opened = opened === p ? null : p;
    preview = null;
    result = null;
  }

  async function prepare(p: Tool, what: 'install' | 'remove') {
    opened = p;
    action = what;
    busy = true;
    result = null;
    preview = null;
    try {
      preview = await callOrThrow<SetupPreview>('connections_prepare', {
        provider: p,
        action: what,
        mode: modes[p],
        removeLegacy: (itemOf(p)?.legacy ?? 0) > 0 && legacy[p],
      });
    } catch (e) {
      result = { provider: p, ok: false, text: String(e) };
    } finally {
      busy = false;
    }
  }

  /** Seçim değişti: açık önizleme eski seçime göreydi, yenilenir. */
  function changed(p: Tool) {
    if (preview?.provider === p) void prepare(p, action);
  }

  function cancel(p: Tool) {
    preview = null;
    if (off || !itemOf(p)?.installed) opened = null;
  }

  async function apply(p: Tool) {
    if (!preview) return;
    busy = true;
    result = null;
    try {
      ui.connections = await callOrThrow<Inspection[]>('connections_apply', { id: preview.id });
      const name = TOOLS.find(t => t.provider === p)!.name;
      const text = !itemOf(p)?.installed
        ? `${name} bağlantısı kaldırıldı.`
        : p === 'codex'
          ? "Kaydedildi. Codex'te /hooks ile yeni kayıtları güvenilir olarak işaretle, sonra yeni bir tur başlat."
          : 'Kaydedildi. Claude Code değişikliği kendiliğinden algılar; görünmezse Claude Code’u yeniden başlat.';
      result = { provider: p, ok: true, text };
      preview = null;
      opened = null;
    } catch (e) {
      result = { provider: p, ok: false, text: String(e) };
    } finally {
      busy = false;
    }
  }

  onMount(() => {
    void refreshConnections();
    if (inTauri) void call<boolean>('power_present').then(p => (hasBattery = p ?? false));
    return on<AgentsSnapshot['lastEvents']>('agents://last', last => {
      for (const item of ui.connections) item.lastEventAt = last[item.provider];
    });
  });
</script>

{#snippet stillHooked()}
  {#if hooked.length}
    <span class="warn">{hooked.join(' ve ')} bağlantısı hâlâ kurulu: her olayda köprü bir anlığına açılıp kapanır. Tamamen durdurmak için aşağıdan kaldır.</span>
  {/if}
{/snippet}

{#snippet newLook(on: boolean)}
  {#if on && classic}
    <span class="warn">Yalnız Yeni görünümde. <button class="link" onclick={() => go('gorunum')}>Görünüm</button></span>
  {/if}
{/snippet}

<Group>
  <Row id="ai.yapay-zeka-kullan" checked={!off} onchange={v => void update(s => setNoAi(s, !v))}>
    {#snippet below()}{#if off}{@render stillHooked()}{/if}{/snippet}
  </Row>
  {#if !off}
    <Row id="ai.oturumlari-adada-goster" checked={agentsOn} onchange={v => void update(s => setOn(s, 'agents', v))}>
      {#snippet below()}{#if !agentsOn && !widgetOn(data.settings, 'agents')}{@render stillHooked()}{/if}<WidgetOnly module="agents" />{/snippet}
    </Row>
  {/if}
</Group>

{#if tools.length}
  <Group title="Bağlı araçlar">
    {#each tools as t (t.provider)}
      {@const p = t.provider}
      {@const item = itemOf(p)}
      <Row id={t.row} text={stateText(item)}>
        {#snippet below()}
          {#if item?.error}<span class="err">{item.error}</span>{/if}
          {#if item && !item.hookReady}<span class="err">Köprü (zodyvel-hook.exe) bulunamadı.</span>{/if}
          {#if item?.needsUpdate}<span class="warn">Kayıtlar eski: adadaki bazı özellikler (soru cevaplama, plan onayı, engellenen işlemler) çalışmaz. “Güncelle”ye bas.</span>{/if}
          {#if result?.provider === p}<span class={result.ok ? 'ok' : 'err'}>{result.text}</span>{/if}
        {/snippet}
        {#if item}
          {#if item.error}<span class="pill bad">Okunamadı</span>
          {:else if item.needsUpdate}<span class="pill warn">Güncelleme gerekli</span>{/if}
          {#if off}
            <button class="btn" disabled={busy || !!item.error} onclick={() => prepare(p, 'remove')}>Kaldır</button>
          {:else if item.installed}
            <button class="btn" aria-expanded={opened === p} onclick={() => toggleOpen(p)}>{opened === p ? 'Kapat' : 'Değiştir'}</button>
            {#if item.needsUpdate}<button class="btn primary" disabled={busy || !!item.error} onclick={() => prepare(p, 'install')}>Güncelle</button>{/if}
          {:else}
            <button class="btn primary" disabled={busy || !!item.error || !item.hookReady} onclick={() => prepare(p, 'install')}>Bağla…</button>
          {/if}
        {/if}
      </Row>
      {#if item && opened === p}
        <div class="sub stack">
          {#if !off}
            <small class="mono path">{item.path}</small>
            {#if item.installed}
              <small>
                {#if item.lastEventAt}
                  {@const ago = since(item.lastEventAt, now)}
                  Son olay: {ago === 'şimdi' ? ago : `${ago} önce`}
                {:else if p === 'codex'}
                  Henüz olay gelmedi. Codex'te /hooks ile kayıtları güvenilir olarak işaretleyip yeni bir tur başlat.
                {:else}
                  Henüz olay gelmedi. Claude Code'da yeni bir tur başlat.
                {/if}
              </small>
            {/if}
            <div class="line">
              <Seg label="{t.name} bağlantı modu" options={MODES} value={modes[p]} disabled={busy} onpick={m => ((modes[p] = m), changed(p))} />
              {#if item.legacy > 0}
                <label class="legacy"><input type="checkbox" disabled={busy} checked={legacy[p]} onchange={e => ((legacy[p] = e.currentTarget.checked), changed(p))} /> Eski İzlek kayıtlarını ({item.legacy}) da kaldır</label>
              {/if}
              {#if item.installed}
                <span class="sp"></span>
                <button class="btn" disabled={busy || !!item.error} onclick={() => prepare(p, 'remove')}>Kaldır</button>
                <button class="btn primary" disabled={busy || !!item.error} onclick={() => prepare(p, 'install')}>Güncelle</button>
              {/if}
            </div>
          {/if}
          {#if preview?.provider === p}
            <FilePreview {preview} title="Şu değişiklikler yapılacak:" {busy} onapply={() => apply(p)} oncancel={() => cancel(p)} />
          {/if}
        </div>
      {/if}
    {/each}
  </Group>
{/if}

{#if !off}
  <Group>
    <Row id="ai.limit-ve-kullanim" to="limit" />
    <Row id="ai.zody-asistani" to="zody" />
    <Row id="ai.zodynin-isleri" to="isler" />
  </Group>

  <Group>
    <Row id="ai.plan-onayi-adada" checked={f.planReview} onchange={v => set('planReview', v)} />
    <Row id="ai.ai-calisirken-bilgisayar-uyumasin" checked={f.keepAwake} onchange={v => set('keepAwake', v)}>
      {#snippet below()}
        {#if f.keepAwake && !agentsOn}<span class="warn">“Oturumları adada göster” kapalı; bu da çalışmaz.</span>{/if}
      {/snippet}
    </Row>
    {#if hasBattery && f.keepAwake}
      <Row id="ai.pildeyken-de" checked={f.keepAwakeBattery} onchange={v => set('keepAwakeBattery', v)} />
    {/if}
  </Group>

  <More page="ai">
    <Row id="ai.ajana-not" checked={f.agentNotes} onchange={v => set('agentNotes', v)} />
    <Row id="ai.yazma-sahnesi" checked={f.writeScene} onchange={v => set('writeScene', v)}>
      {#snippet below()}{@render newLook(f.writeScene)}{/snippet}
    </Row>
    <Row id="ai.yeni-gorev-ve-devam" checked={f.newTask} onchange={v => set('newTask', v)}>
      {#snippet below()}{#if f.newTask && !f.writeScene}<span class="warn">Yazma sahnesi kapalı; görünmez.</span>{/if}{/snippet}
    </Row>
    <Row id="ai.karti-sonraya-katla" checked={f.foldCard} onchange={v => set('foldCard', v)}>
      {#snippet below()}{@render newLook(f.foldCard)}{/snippet}
    </Row>
    <Row id="ai.onaya-ve-terminale-git-kisayollari" checked={f.jumpKeys} onchange={v => set('jumpKeys', v)}>
      {#snippet below()}{@render newLook(f.jumpKeys)}{/snippet}
    </Row>
    <Row id="ai.model-ve-baglam-dolulugu" checked={f.agentContext} onchange={v => set('agentContext', v)} />
    <Row id="ai.dongu-uyarisi" checked={f.loopAlert} onchange={v => set('loopAlert', v)} />
    {#if data.settings.appearance.layout === 'cockpit'}
      <Row id="ai.dunden-kalani-hatirla" checked={f.recall} onchange={v => set('recall', v)} />
    {/if}
  </More>
{/if}

<style>
  .stack {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 10px;
  }
  .stack small {
    color: var(--text-2);
    font-size: var(--fs-12);
  }
  .stack .path {
    color: var(--text-3);
    font-size: var(--fs-11);
    overflow-wrap: anywhere;
  }
  .line {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
  }
  .sp {
    flex: 1;
  }
  .legacy {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    color: var(--text-2);
    font-size: var(--fs-12);
    cursor: pointer;
  }
  .legacy input {
    accent-color: var(--accent);
  }
  .ok {
    color: var(--green);
    font-size: var(--fs-12);
  }
</style>
