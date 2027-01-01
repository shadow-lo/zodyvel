<script lang="ts">
  // Zody asistanı: sohbet sekmesi, soru çubuğu, AI aracı ile cevaplama ve izinler. Zodyvel AI aracının kimlik bilgilerini
  // okumaz, saklamaz, taşımaz; durum yalnız `ai --version` ve küçük bir deneme isteğiyle anlaşılır.
  // AI aracı ile cevaplama kapalıyken süreç açılmaz, durum da yoklanmaz. İzinler o zaman da görünür, ama yalnız azaltılır.
  import { onMount } from 'svelte';
  import { ACCESS_LEVELS, accessGet, accessSet, auditClear, auditLine, auditRecent, levelLocked, onAccessChanged, onPendingActions, type AccessLevel, type AccessState, type AuditEntry } from '../../lib/actions';
  import { installLine, loginLine, MODEL_LABELS, parseLogin, type BrainStatus, type LoginState, type ModelPref } from '../../lib/brain';
  import { call, callOrThrow, on } from '../../lib/ipc';
  import type { RemoteInfo } from '../../lib/remote';
  import { data } from '../../lib/store.svelte';
  import { go, update } from '../state.svelte';
  import Group from '../ui/Group.svelte';
  import More from '../ui/More.svelte';
  import Row from '../ui/Row.svelte';
  import Seg from '../ui/Seg.svelte';

  const f = $derived(data.settings.features);
  const classic = $derived(data.settings.appearance.look !== 'new');
  const enabled = $derived(data.settings.modules.brain ?? false);
  const model = $derived((data.settings.brain?.model ?? 'auto') as ModelPref);
  const MODELS = (['auto', 'fast', 'long'] as const).map(id => ({ id, name: MODEL_LABELS[id].label }));
  const LEVELS = ACCESS_LEVELS.map(l => ({ id: l.id, name: l.label }));
  /** Seçili seviyenin kısa anlatımı; tamamı "?" altında. */
  const SHORT: Record<AccessLevel, string> = {
    closed: 'Zody yalnız konuşur ve önerir; hiçbir eylem yapmaz.',
    low: 'Geri alınabilir işleri sormadan yapar, hepsi kayda geçer.',
    mid: 'Daha çok iş yapar; kritik olanda önce onay kartı çıkar.',
  };

  let status = $state<BrainStatus | null>(null);
  let login = $state<{ state: LoginState; detail: string }>({ state: 'untested', detail: '' });
  let testing = $state(false);
  const install = $derived(installLine(status));
  const loginInfo = $derived(loginLine(status, login));

  const refresh = async () => {
    status = enabled ? ((await call<BrainStatus>('brain_status')) ?? null) : null;
  };

  async function toggle(on: boolean) {
    await update(s => (s.modules.brain = on));
    login = { state: 'untested', detail: '' };
    await refresh();
  }

  async function test() {
    testing = true;
    try {
      login = parseLogin(await callOrThrow<string>('brain_check_login'));
    } catch (e) {
      login = { state: 'unknown', detail: String(e) };
    } finally {
      testing = false;
    }
  }

  // Erişim: seviyeyi yalnız bu seçici (fareyle) değiştirir.
  let access = $state<AccessState | null>(null);
  let accessError = $state('');
  let recent = $state<AuditEntry[]>([]);
  const level = $derived(access?.level ?? 'closed');

  const loadAccess = async () => {
    access = (await accessGet()) ?? null;
    recent = (await auditRecent(30)) ?? [];
  };

  // Uzaktan Kontrol: Erişim Orta + bu anahtar. Zodyvel yeniden açılınca anahtar kendiliğinden kapanır.
  let remote = $state<RemoteInfo | null>(null);
  let remoteError = $state('');
  const loadRemote = async () => {
    remote = (await call<RemoteInfo>('remote_info')) ?? null;
  };
  async function setRemote(on: boolean) {
    remoteError = '';
    try {
      remote = await callOrThrow<RemoteInfo>('remote_set_experimental', { on });
      recent = (await auditRecent(30)) ?? [];
    } catch (e) {
      remoteError = String(e);
      await loadRemote();
    }
  }

  async function pick(next: AccessLevel) {
    accessError = '';
    try {
      access = await accessSet(next);
      recent = (await auditRecent(30)) ?? [];
      await loadRemote();
    } catch (e) {
      accessError = String(e);
    }
  }

  onMount(() => {
    void refresh();
    const offs = [
      on('brain://status', () => void refresh()),
      onAccessChanged(() => void loadAccess()),
      onPendingActions(() => void loadAccess()),
      on('remote://info', () => void loadRemote()),
    ];
    return () => offs.forEach(off => off());
  });
  $effect(() => {
    void enabled;
    void loadAccess();
    void loadRemote();
  });

  // Dosya kopyalama/taşıma eylemleri yalnız bu klasörlerde çalışır. Zody bu listeyi değiştiremez.
  const folders = $derived(data.settings.brain?.allowedFolders ?? []);
  async function addFolder() {
    const picked = await call<string | null>('brain_pick_folder');
    if (!picked || folders.some(x => x.toLowerCase() === picked.toLowerCase())) return;
    await update(s => (s.brain = { model: s.brain?.model ?? 'auto', ...s.brain, allowedFolders: [...(s.brain?.allowedFolders ?? []), picked] }));
  }
  const removeFolder = (path: string) =>
    update(s => (s.brain = { model: s.brain?.model ?? 'auto', ...s.brain, allowedFolders: (s.brain?.allowedFolders ?? []).filter(x => x !== path) }));

  async function clearLog() {
    await auditClear();
    recent = [];
  }
</script>

<Group>
  <Row id="zody.zody-ile-konus" checked={f.zodyChat} onchange={v => void update(s => (s.features.zodyChat = v))}>
    {#snippet below()}
      {#if f.zodyChat && classic}
        <span class="warn">Yalnız Yeni görünümde. <button class="link" onclick={() => go('gorunum')}>Görünüm</button></span>
      {/if}
    {/snippet}
  </Row>
  <Row
    id="zody.zodyye-sor"
    help={`${data.settings.shortcuts.ask || 'Kısayol'} ile adayı açmadan ekranın üstünde tek satırlık çubuk: hesap (12*7) orada yapılır; “10 dk sayaç”, “yapılacaklara süt al ekle” gibi işler AI'sız, diğer sorular Zody asistanına gider. Riskli işler yine onay ister. Yazdığın hiçbir yere kaydedilmez. Kapalıyken kısayol ve pencere yok.`}
    checked={f.askBar}
    onchange={v => void update(s => (s.features.askBar = v))}
  >
    {#snippet below()}
      {#if f.askBar && !data.settings.shortcuts.ask}
        <span class="warn">Kısayol atanmamış. <button class="link" onclick={() => go('kisayol', 'kisayol.ask')}>Kısayollar</button></span>
      {/if}
    {/snippet}
  </Row>
</Group>

<Group>
  <Row id="zody.claude-ile-cevaplasin" checked={enabled} onchange={v => void toggle(v)}>
    <span class="pill">Deneysel</span>
  </Row>
  {#if enabled}
    <Row id="zody.claude-code-durumu" text={install.tone === 'bad' ? '' : install.text}>
      {#snippet below()}{#if install.tone === 'bad'}<span class="err">{install.text}</span>{/if}{/snippet}
      {#if install.tone === 'ok'}<span class="pill ok">Hazır</span>{/if}
    </Row>
    <Row id="zody.giris" text={loginInfo.tone === 'bad' || loginInfo.tone === 'warn' ? '' : loginInfo.text}>
      {#snippet below()}
        {#if loginInfo.tone === 'bad'}<span class="err">{loginInfo.text}</span>
        {:else if loginInfo.tone === 'warn'}<span class="warn">{loginInfo.text}</span>{/if}
      {/snippet}
      <button class="btn" disabled={!status?.installed || testing} onclick={test}>{testing ? 'Deneniyor…' : 'Giriş denemesi'}</button>
    </Row>
    <Row id="zody.model" help={`${MODEL_LABELS[model].note}. Sonnet, Haiku'dan yavaş ve daha çok kota harcar.`}>
      <Seg label="Model" options={MODELS} value={model} onpick={m => void update(s => (s.brain = { ...s.brain, model: m }))} />
    </Row>
  {/if}
</Group>

<Group title="İzinler">
  {#if !enabled}<p class="note">Claude ile cevaplama kapalıyken izinler yalnız azaltılabilir.</p>{/if}
  <Row id="zody.erisim" text={SHORT[level]} help={ACCESS_LEVELS.find(l => l.id === level)?.note}>
    {#snippet below()}
      {#if access?.stopped}<span class="warn">Acil durdurma basıldı: bu oturumda Zody Kapalı sayılıyor. Seviyeyi yeniden seçince geri gelir.</span>{/if}
      {#if accessError}<span class="err">{accessError}</span>{/if}
    {/snippet}
    <Seg label="Erişim" options={LEVELS} value={(access?.stopped ? '' : level) as AccessLevel} locked={l => levelLocked(enabled, access, l)} onpick={l => void pick(l)} />
  </Row>
  {#if level === 'mid' || remote?.experimental}
    <Row id="zody.uzaktan-kontrol" checked={remote?.experimental ?? false} disabled={!enabled && !remote?.experimental} onchange={v => void setRemote(v)}>
      {#snippet below()}
        {#if level !== 'mid'}<span class="warn">Önce erişim seviyesini Orta yap.</span>{/if}
        {#if remoteError}<span class="err">{remoteError}</span>{/if}
      {/snippet}
      <span class="pill">Deneysel</span>
    </Row>
  {/if}
  <Row
    id="zody.uygulama-acarken-onay-iste"
    checked={!(data.settings.brain?.appOpenNoConfirm ?? false)}
    disabled={!enabled && !(data.settings.brain?.appOpenNoConfirm ?? false)}
    onchange={v => void update(s => (s.brain = { model: s.brain?.model ?? 'auto', ...s.brain, appOpenNoConfirm: !v }))}
  />
  <Row id="zody.izinli-klasorler">
    <button class="btn" disabled={!enabled || folders.length >= 8} onclick={addFolder}>Klasör ekle</button>
  </Row>
  {#if folders.length}
    <div class="sub">
      <ul>
        {#each folders as path (path)}
          <li><span>{path}</span><button class="link" onclick={() => removeFolder(path)}>Kaldır</button></li>
        {/each}
      </ul>
    </div>
  {/if}
</Group>

<More page="zody">
  <Row id="zody.son-eylemler" text={recent.length ? undefined : 'Henüz eylem yok.'}>
    <button class="btn" disabled={recent.length === 0} onclick={clearLog}>Kaydı temizle</button>
  </Row>
  {#if recent.length}
    <div class="sub">
      <ul class="log">
        {#each recent as e (e.t + e.eylem + e.onay)}
          <li title={e.ozet}>{auditLine(e)}</li>
        {/each}
      </ul>
    </div>
  {/if}
</More>

<style>
  .note {
    margin: 0;
    padding: 12px 18px 4px;
    color: var(--text-3);
    font-size: var(--fs-12-5);
  }
  ul {
    display: grid;
    gap: 6px;
    margin: 0;
    padding: 0;
    list-style: none;
    color: var(--text-2);
    font-size: var(--fs-12-5);
  }
  li {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    gap: 2px 12px;
    overflow-wrap: anywhere;
  }
  li span {
    flex: 1 1 200px;
    min-width: 0;
  }
  .log {
    gap: 3px;
    max-height: 200px;
    overflow: auto;
    font-size: var(--fs-12);
    font-variant-numeric: tabular-nums;
  }
</style>
