<script lang="ts">
  // Mesaj ve mail: Discord ve WhatsApp, seçilen uygulamaların Windows bildirimleri, hesaplar. İki bildirim özelliği tek
  // Windows iznini paylaşır; ikisi de kapalıyken izin ve uygulama listesi okunmaz.
  import { onMount, untrack } from 'svelte';
  import { call } from '../../lib/ipc';
  import { hub, sourceState, watchSources } from '../../lib/sources.svelte';
  import type { SourceId } from '../../lib/sources';
  import { data } from '../../lib/store.svelte';
  import type { MsgApp, NoteApp } from '../../lib/types';
  import { winIcon } from '../../lib/win-notes.svelte';
  import { isOn } from '../../lib/modules';
  import { setChannel, shownChannels } from '../channels';
  import { update } from '../state.svelte';
  import Group from '../ui/Group.svelte';
  import Row from '../ui/Row.svelte';

  onMount(() => watchSources());

  const NO_CALLS = { on: false, discord: true, whatsapp: true };
  const NO_MESSAGES = { ...NO_CALLS, hideText: false };
  const calls = $derived(shownChannels({ ...NO_CALLS, ...data.settings.calls }));
  const messages = $derived({ ...NO_MESSAGES, ...data.settings.messages });
  const msg = $derived(shownChannels(messages));
  const messagesOn = $derived(msg.discord || msg.whatsapp);

  const setCall = (app: MsgApp, on: boolean) => update(s => (s.calls = setChannel({ ...NO_CALLS, ...s.calls }, app, on)));
  async function setMessage(app: MsgApp, on: boolean) {
    const first = on && !messagesOn;
    await update(s => (s.messages = setChannel({ ...NO_MESSAGES, ...s.messages }, app, on)));
    if (first) await askAccess();
  }

  // Windows bildirimleri: uygulamalar tek tek seçilir.
  const win = $derived(data.settings.winNotes ?? { on: false, apps: [] });
  const winOn = $derived(win.on);
  let known = $state.raw<NoteApp[] | null>(null);
  let search = $state('');
  const same = (a: string, b: string) => a.toLowerCase() === b.toLowerCase();
  const isPicked = (id: string) => win.apps.some(a => same(a.id, id));
  /** Seçilenler listede olmasa da (kaldırılmış uygulama) görünür: kapatılabilsin. */
  const listed = $derived.by(() => {
    const all = [...win.apps.filter(a => !known?.some(k => same(k.id, a.id))), ...(known ?? [])];
    const q = search.trim().toLocaleLowerCase('tr');
    return q ? all.filter(a => a.name.toLocaleLowerCase('tr').includes(q)) : all;
  });
  function pickApp(app: NoteApp, on: boolean) {
    void update(s => {
      const rest = (s.winNotes?.apps ?? []).filter(a => !same(a.id, app.id));
      s.winNotes = { on: s.winNotes?.on ?? false, apps: on ? [...rest, app] : rest };
    });
  }

  type Access = 'allowed' | 'denied' | 'unspecified';
  let access = $state<Access | null>(null);
  let asking = $state(false);
  async function readApps() {
    if (winOn && access === 'allowed') known = (await call<NoteApp[]>('win_notes_apps')) ?? [];
  }
  async function askAccess() {
    asking = true;
    access = (await call<Access>('notifs_request_access')) ?? access;
    asking = false;
    await readApps();
  }
  /** İzin Windows Ayarları'ndan verilmiş olabilir: o zaman istek soru sormadan dinlemeyi başlatır. */
  async function readAccess() {
    if (!(messagesOn || winOn) || asking) return;
    const now = (await call<Access>('notifs_status')) ?? null;
    if (asking) return;
    if (now === 'allowed' && access !== null && access !== 'allowed') return void askAccess();
    access = now;
    await readApps();
  }
  // Ayarlar sonradan yüklenebilir; biri açılınca izin (ve liste) okunur.
  $effect(() => {
    const wanted = [messagesOn, winOn].includes(true);
    if (wanted) untrack(() => void readAccess());
  });

  /** Hesabın şu anki durumu; kapalıyken satırın kendi açıklaması kalır. */
  function sourceLine(id: SourceId): string | undefined {
    if (!isOn(data.settings, id)) return undefined;
    if (hub.paused) return 'Duraklatıldı (tepsi)';
    const s = sourceState(id);
    switch (s.status) {
      case 'ok':
        return `Bağlı · ${s.account ?? ''}`;
      case 'connecting':
        return 'Bağlanıyor…';
      case 'error':
        return s.error ?? 'Hata';
      case 'needs_setup':
        return 'Bağla';
      default:
        return undefined;
    }
  }
</script>

<svelte:window onfocus={() => void readAccess()} />

<Group title="Discord">
  <Row id="mesaj.discord-aramalari" checked={calls.discord} onchange={on => setCall('discord', on)} />
  <Row id="mesaj.discord-mesajlari" checked={msg.discord} onchange={on => setMessage('discord', on)} />
</Group>

<Group title="WhatsApp">
  <Row id="mesaj.whatsapp-aramalari" checked={calls.whatsapp} onchange={on => setCall('whatsapp', on)} />
  <Row id="mesaj.whatsapp-mesajlari" checked={msg.whatsapp} onchange={on => setMessage('whatsapp', on)} />
</Group>

<Group>
  {#if (messagesOn || winOn) && access !== null && access !== 'allowed'}
    <Row
      id="mesaj.windows-izni"
      text={access === 'denied' ? 'İzin verilmemiş. Windows Ayarları › Gizlilik ve güvenlik › Bildirimler sayfasından açabilirsin.' : 'Windows, bildirimleri okumak için sana sorar. İzin vermezsen hiçbir şey okunmaz.'}
    >
      <button type="button" class="btn" disabled={asking} onclick={askAccess}>{asking ? 'Bekleniyor…' : 'İzin iste'}</button>
    </Row>
  {/if}
  {#if messagesOn}
    <Row id="mesaj.mesaj-metnini-gizle" checked={messages.hideText} onchange={on => update(s => (s.messages = { ...NO_MESSAGES, ...s.messages, hideText: on }))} />
  {/if}
  <Row id="mesaj.diger-uygulamalarin-bildirimleri" checked={winOn} onchange={on => update(s => (s.winNotes = { apps: [], ...s.winNotes, on }))} />
  {#if winOn && access === 'allowed'}
    <Row id="mesaj.uygulamalar" text={win.apps.length ? `${win.apps.length} uygulama seçili.` : 'Henüz uygulama seçmedin; adada bir şey çıkmaz.'}>
      <input class="tf" type="search" placeholder="Uygulama ara" aria-label="Uygulama ara" bind:value={search} />
    </Row>
    <div class="sub">
      <div class="apps">
        {#each listed as a (a.id.toLowerCase())}
          {@const url = winIcon(a.id)}
          <label class="app">
            {#if url}<img src={url} alt="" />{:else}<span class="ph"></span>{/if}
            <span class="nm" title={a.name}>{a.name}</span>
            <input class="switch" type="checkbox" role="switch" aria-label={a.name} checked={isPicked(a.id)} onchange={e => pickApp(a, e.currentTarget.checked)} />
          </label>
        {:else}
          <p class="none">{known === null ? 'Liste okunuyor…' : search ? 'Bu adla uygulama yok.' : 'Bildirim gönderen uygulama bulunamadı.'}</p>
        {/each}
      </div>
      <p>Rahatsız etme açıkken, tam ekranda ve modda "Yalnız AI bildirimleri" açıkken bunlar adada çıkmaz; Windows'un bildirim merkezinde durur.</p>
    </div>
  {/if}
</Group>

<Group title="Hesaplar">
  <Row id="mesaj.mail" to="mail" text={sourceLine('mail')} />
  <Row id="mesaj.github" to="github" text={sourceLine('github')} />
</Group>

<style>
  .apps {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(210px, 1fr));
    gap: 2px 18px;
    max-height: 300px;
    overflow-y: auto;
  }
  .app {
    display: flex;
    align-items: center;
    gap: 10px;
    min-width: 0;
    min-height: 38px;
    cursor: pointer;
  }
  img,
  .ph {
    width: 20px;
    height: 20px;
    flex: none;
    object-fit: contain;
  }
  .ph {
    border-radius: 6px;
    background: var(--surface-3);
  }
  .nm {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  p {
    margin: 8px 0 0;
    color: var(--text-3);
    font-size: var(--fs-12);
  }
  .none {
    grid-column: 1 / -1;
    margin: 0;
    padding: 8px 0;
  }
</style>
