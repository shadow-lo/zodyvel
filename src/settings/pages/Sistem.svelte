<script lang="ts">
  // Zodyvel: Windows ile başlat, güncelleme, sorun bildirme, verilerin yeri.
  import { onMount } from 'svelte';
  import { call, callOrThrow, inTauri } from '../../lib/ipc';
  import { reportText, webviewVersion, type ReportInfo } from '../../lib/report';
  import { data, requestDemoApproval } from '../../lib/store.svelte';
  import { defaultFeatures } from '../../lib/types';
  import { setAutostart, ui, update } from '../state.svelte';
  import Group from '../ui/Group.svelte';
  import More from '../ui/More.svelte';
  import Row from '../ui/Row.svelte';

  type Found = { version: string } | null;
  let checking = $state(false);
  let updateMsg = $state('');

  async function checkUpdate(): Promise<void> {
    checking = true;
    updateMsg = '';
    try {
      const found = await callOrThrow<Found>('update_check');
      updateMsg = found ? `Yeni sürüm ${found.version} bulundu; güncelleme penceresi açıldı.` : 'Zodyvel güncel.';
    } catch (e) {
      updateMsg = `Denetlenemedi: ${e}`;
    } finally {
      checking = false;
    }
  }

  let busy = $state(false);
  let text = $state('');
  let copied = $state<'ok' | 'fail' | null>(null);
  let info = $state<ReportInfo | null>(null);
  let showText = $state(false);

  // Tarayıcı önizlemesinde Rust yok: örnek veri.
  const PREVIEW: ReportInfo = { version: '0.6.0', windows: 'Windows 11 Home 24H2 (derleme 26100.2894)', screens: ['1920×1080 · %125 (birincil)'], debugOn: false, log: null };

  async function collect(): Promise<void> {
    info = (await call<ReportInfo>('report_info')) ?? (inTauri ? null : PREVIEW);
    if (!info) throw new Error('rapor alınamadı');
    text = reportText(info, $state.snapshot(data.settings), webviewVersion(navigator.userAgent));
  }

  async function copy(value: string): Promise<boolean> {
    try {
      await navigator.clipboard.writeText(value);
      return true;
    } catch {
      // Pano izni verilmediyse eski yol: gizli metin alanından kopyala.
      const area = document.createElement('textarea');
      area.value = value;
      area.style.cssText = 'position:fixed;opacity:0';
      document.body.append(area);
      area.select();
      const ok = document.execCommand('copy');
      area.remove();
      return ok;
    }
  }

  async function report(): Promise<void> {
    busy = true;
    copied = null;
    try {
      await collect();
      copied = (await copy(text)) ? 'ok' : 'fail';
    } catch {
      copied = 'fail';
    } finally {
      busy = false;
    }
  }

  // "Ayrıntılı kayıt" düğmesi gerçek durumu göstersin (ZODYVEL_DEBUG=1 ile açılmış olabilir).
  onMount(() => void collect().catch(() => {}));

  async function setDebug(on: boolean): Promise<void> {
    await call('report_debug', { on });
    await collect().catch(() => {});
    copied = null;
  }

  const auto = $derived(ui.autostart);
  const autoText = $derived(
    !auto?.available
      ? "Geliştirme sürümünde kapalı; kurulu Zodyvel'de çalışır."
      : auto.disabledBySystem
        ? "Görev Yöneticisi → Başlangıç uygulamaları'nda kapatılmış. Buradan açarsan orada da açılır."
        : undefined,
  );
  const changed = $derived(JSON.stringify(data.settings.features) !== JSON.stringify(defaultFeatures()));
  let reading = $state(false);
</script>

<Group>
  <Row id="sistem.windows-ile-baslat" text={autoText} disabled={!auto?.available} checked={auto?.enabled ?? false} onchange={v => setAutostart(v)}>
    {#snippet below()}
      {#if auto?.otherPath && auto.enabled}
        <span class="warn">
          Kayıt başka bir konumdaki Zodyvel'i başlatıyor: <span class="mono">{auto.otherPath}</span>
          <button class="link" onclick={() => setAutostart(true)}>Bu kopyayı kaydet</button>
        </span>
      {/if}
      {#if ui.autostartError}<span class="warn">{ui.autostartError}</span>{/if}
    {/snippet}
  </Row>
  <Row id="sistem.guncellemeleri-denetle" text={info ? `Sürüm ${info.version}` : undefined}>
    <button class="btn" disabled={checking} onclick={checkUpdate}>{checking ? 'Denetleniyor…' : 'Denetle'}</button>
    {#snippet below()}{#if updateMsg}<span class="ok" role="status">{updateMsg}</span>{/if}{/snippet}
  </Row>
</Group>

<Group title="Yardım">
  <Row id="sistem.sorun-bildir">
    <button class="btn" disabled={busy} onclick={report}>{busy ? 'Hazırlanıyor…' : 'Sorun bildir'}</button>
    {#snippet below()}
      {#if copied === 'ok'}
        <span class="ok" role="status">Kopyalandı. <button class="link" onclick={() => (showText = !showText)}>{showText ? 'Gizle' : 'Neyi kopyaladığını gör'}</button></span>
      {:else if copied === 'fail'}
        <span class="err" role="status">Kopyalanamadı. <button class="link" onclick={() => (showText = !showText)}>Metni göster</button> ve elle seç.</span>
      {/if}
    {/snippet}
  </Row>
  {#if showText && text}
    <div class="sub"><textarea readonly rows="12" value={text} aria-label="Kopyalanan rapor"></textarea></div>
  {/if}
  <Row id="sistem.tanitim-turu">
    <button class="btn" onclick={() => update(s => (s.island.welcomed = false))}>Göster</button>
  </Row>
</Group>

<Group title="Gizlilik">
  <Row id="sistem.veriler"><button class="btn" onclick={() => call('open_data_folder')}>Klasörü aç</button></Row>
</Group>

<More page="sistem">
  <Row
    id="sistem.ayrintili-kayit"
    help={info && !info.debugOn
      ? "Ayrıntılı kayıt kapalı; aç ve sorunu tekrarla, sonra Sorun bildir'e bas. Kayıt yalnız kısa tanı satırları yazar (komut, dosya adı ya da mesaj yazmaz)."
      : 'Kısa tanı satırları bilgisayarda bir dosyaya yazılır. Sorun geçince kapatabilirsin.'}
    checked={info?.debugOn ?? false}
    onchange={setDebug}
  />
  <Row id="sistem.ornek-istekler">
    <button class="btn" onclick={() => requestDemoApproval('permission')}>Onay</button>
    <button class="btn" onclick={() => requestDemoApproval('question')}>Soru</button>
    <button class="btn" onclick={() => requestDemoApproval('plan')}>Plan</button>
  </Row>
  <Row id="sistem.nasil-calisir"><button class="btn" aria-expanded={reading} onclick={() => (reading = !reading)}>{reading ? 'Gizle' : 'Oku'}</button></Row>
  {#if reading}
    <div class="sub how">
      <p>Köprü araç adını, komutu ya da dosya yolunu, oturumu ve komut çıktısının sonunu bu bilgisayardaki Zodyvel'e taşır. Okunan satırlar ve çıktılar yalnız ekranda gösterilir; diske yazılmaz, bilgisayardan çıkmaz.</p>
      <p>Boştayken işlemcinin yüzde birinden azını kullanır; ölçümler yalnız ilgili ekran açıkken yapılır.</p>
    </div>
  {/if}
  <Row id="sistem.ozellikleri-varsayilana-dondur">
    <button class="btn" disabled={!changed} onclick={() => update(s => (s.features = defaultFeatures()))}>Varsayılana dön</button>
  </Row>
</More>

<style>
  .how p {
    margin: 0;
    color: var(--text-2);
  }
  .how p + p {
    margin-top: 8px;
  }
  textarea {
    width: 100%;
    resize: vertical;
    font: 11.5px/1.45 Consolas, 'Cascadia Mono', monospace;
    color: var(--text-2);
    background: var(--surface-2);
    border: 1px solid var(--line);
    border-radius: 10px;
    padding: 10px 12px;
  }
</style>
