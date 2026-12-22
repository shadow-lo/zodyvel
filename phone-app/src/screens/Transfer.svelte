<script lang="ts">
  // Aktar (G8b; eskiz: design/telefon-aktarim.html §2): dosya/fotoğraf seç → hazırlananlar → "Gönder" (TEK parmak izi/PIN) →
  // ilerleme ve iptal. Bilgisayarın teklifleri "Kabul" (parmak izi imzası) ile alınır. Gelen dosyalar uygulamanın özel
  // klasöründe durur; Galeri/İndirilenler'e yalnız "Kaydet"e dokununca kopyalanır. Özgün baytlar: küçültme/sıkıştırma yok.
  import { onMount } from 'svelte';
  import Icon from '../ui/Icon.svelte';
  import { ipc, onXferShared } from '../lib/ipc';
  import { errText } from '../lib/format';
  import { active, inboxTag, kind, offers, percent, sendBlock, sizeText, stageNote, xferLine } from '../lib/xfer';
  import type { LiveState, StageResult } from '../lib/types';
  let { live, onchange }: { live: LiveState | null; onchange: () => void } = $props();

  let busy = $state(false);
  let err = $state('');
  let note = $state('');

  const block = $derived(sendBlock(live));
  const staged = $derived(live?.staged ?? []);
  const incoming = $derived(offers(live));
  const rows = $derived((live?.xfers ?? []).filter((x) => !(x.dir === 'in' && x.state === 'offered')));
  const inbox = $derived(live?.inbox ?? []);

  async function run(f: () => Promise<void>) {
    busy = true; err = ''; note = '';
    try { await f(); } catch (e) { err = errText(e); } finally { busy = false; onchange(); }
  }
  const staging = (r: StageResult) => { note = stageNote(r.staged.length, r.rejected); };
  const pick = () => run(async () => { staging(await ipc.xferPick()); });
  const send = () => run(async () => { const n = await ipc.xferSend(); note = `${n} dosya sıraya alındı.`; });
  const drop = (id?: string) => run(async () => { await ipc.xferUnstage(id); });
  const accept = (id: string) => run(async () => { await ipc.xferAccept(id); });
  const decline = (id: string) => run(async () => { await ipc.xferDecline(id); });
  const cancel = (id: string) => run(async () => { await ipc.xferCancel(id); });
  const save = (name: string) => run(async () => { note = `${name} → ${await ipc.xferSave(name)}`; });
  const del = (name: string) => run(async () => { await ipc.xferDelete(name); });

  // Paylaşım menüsünden ("Zodyvel'e gönder") gelen dosyalar hazırlananlara düşer; sonuç notu burada gösterilir.
  onMount(() => {
    let stop: (() => void) | null = null;
    let gone = false;
    onXferShared((r) => { staging(r); onchange(); }).then((f) => { if (gone) f(); else stop = f; }).catch(() => {});
    return () => { gone = true; stop?.(); };
  });
</script>

<div class="body list">
  {#if block}<div class="banner warn">{block}</div>{/if}
  {#if err}<div class="banner err">{err}</div>{/if}
  {#if note}<div class="banner" style="color:var(--green)">{note}</div>{/if}

  <button class="btn pri" style="flex:none" disabled={busy || !!block} onclick={pick}>Dosya / fotoğraf seç</button>
  <div class="hint c">Özgün dosya gider (küçültme ve sıkıştırma yok) · en çok 200 MB</div>

  {#each incoming as x (x.id)}
    <div class="xr att">
      <span class="ico2">{kind(x.name)}</span>
      <span class="tx"><b>{x.name}</b><small>{xferLine(x)}</small></span>
      <button class="btn pri sm" disabled={busy} onclick={() => accept(x.id)}><Icon name="finger" size={14} />Kabul</button>
      <button class="btn gh sm" disabled={busy} onclick={() => decline(x.id)}>Reddet</button>
    </div>
  {/each}

  {#if staged.length}
    <div class="dh"><b>Gönderilecek</b><small>{staged.length} dosya · tek parmak izi</small></div>
    {#each staged as f (f.id)}
      <div class="xr">
        <span class="ico2">{kind(f.name)}</span>
        <span class="tx"><b>{f.name}</b><small>{sizeText(f.size)} · bilgisayara</small></span>
        <button class="btn gh sm" disabled={busy} aria-label="{f.name} kaldır" onclick={() => drop(f.id)}>×</button>
      </div>
    {/each}
    <div class="xrow">
      <button class="btn pri" disabled={busy || !!block} onclick={send}><Icon name="finger" size={16} />Parmak izi ile gönder</button>
      <button class="btn gh" disabled={busy} onclick={() => drop()}>Vazgeç</button>
    </div>
  {/if}

  {#if rows.length}
    <div class="dh"><b>Aktarımlar</b></div>
    {#each rows as x (x.id)}
      <div class="xr" class:bad={x.state === 'failed'}>
        <span class="ico2">{kind(x.name || 'dosya')}</span>
        <span class="tx">
          <b>{x.name || 'Dosya'}</b><small>{xferLine(x)}</small>
          {#if active(x)}<span class="prog"><i style:width="{percent(x)}%"></i></span>{/if}
        </span>
        {#if active(x)}<button class="btn gh sm" disabled={busy} onclick={() => cancel(x.id)}>İptal</button>{/if}
      </div>
    {/each}
  {/if}

  {#if inbox.length}
    <div class="dh"><b>Gelenler</b><small>uygulamanın özel klasöründe · otomatik açılmaz</small></div>
    {#each inbox as f (f.name)}
      <div class="xr">
        <span class="ico2">{kind(f.name)}</span>
        <span class="tx"><b>{f.name}</b><small>{inboxTag(f)}</small></span>
        <button class="btn gh sm" disabled={busy} onclick={() => save(f.name)}>Kaydet</button>
        <button class="btn gh sm" disabled={busy} aria-label="{f.name} sil" onclick={() => del(f.name)}>Sil</button>
      </div>
    {/each}
  {:else if !staged.length && !rows.length && !incoming.length}
    <div class="empty"><b>Henüz dosya yok</b><span class="t2 small">Seç ya da başka bir uygulamadan Paylaş → Zodyvel'e gönder.</span></div>
  {/if}
</div>

<style>
  /* Sade B: düz satırlar, ince çizgi; renk yalnız durumdan (teklif sarı, hata kırmızı), ilerleme beyaz. */
  .xr { display: flex; align-items: center; gap: 10px; padding: 10px 0; border-bottom: 1px solid var(--line); min-width: 0; }
  .xr.att .tx small { color: var(--st-ask); }
  .xr.bad small { color: var(--st-err); }
  .xr .tx { flex: 1; min-width: 0; display: flex; flex-direction: column; }
  .xr .tx b { font-size: 14px; font-weight: 600; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .xr .tx small { color: var(--text-3); font-size: 12px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .ico2 { width: 32px; height: 32px; border-radius: 9px; background: var(--surface-2); display: grid; place-items: center; font-size: 10px; color: var(--text-2); flex: none; }
  .prog { height: 3px; border-radius: 3px; background: var(--surface-2); margin-top: 6px; overflow: hidden; }
  .prog i { display: block; height: 100%; background: #fff; }
  .xrow { display: flex; gap: 8px; margin-top: 10px; }
  @media (max-width: 340px) { .xr { flex-wrap: wrap; } .xr .tx { flex-basis: calc(100% - 42px); } }
</style>
