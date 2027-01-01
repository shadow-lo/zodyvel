<script lang="ts">
  // Bilgisayar: ölçümler, arama çubuğu, pil, dosya rafı ve site izleme.
  import { onMount } from 'svelte';
  import { call, inTauri } from '../../lib/ipc';
  import { isOn, noAi } from '../../lib/modules';
  import { data } from '../../lib/store.svelte';
  import type { Features } from '../../lib/types';
  import SiteWatch from '../SiteWatch.svelte';
  import { go, update } from '../state.svelte';
  import Group from '../ui/Group.svelte';
  import ModuleSwitch from '../ui/ModuleSwitch.svelte';
  import Row from '../ui/Row.svelte';

  const f = $derived(data.settings.features);
  const systemOn = $derived(isOn(data.settings, 'system'));
  const shelfOn = $derived(isOn(data.settings, 'shelf'));
  const classic = $derived(data.settings.appearance.look !== 'new');
  const searchKey = $derived(data.settings.shortcuts.search);
  const set = <K extends keyof Features>(key: K, value: Features[K]) => update(s => (s.features[key] = value));

  // Pil var mı: sayfa açılınca bir kez sorulur; yoksa (masaüstü) pil satırları çizilmez.
  let hasBattery = $state(!inTauri);
  onMount(() => {
    if (inTauri) void call<boolean>('power_present').then(p => (hasBattery = p ?? false));
  });
</script>

{#snippet needsWriting()}
  <span class="warn">Dosya rafı ve Yazma sahnesi açık olmalı. <button type="button" class="link" onclick={() => go('ai', 'ai.yazma-sahnesi')}>Yazma sahnesi</button></span>
{/snippet}

<Group>
  <ModuleSwitch id="pc.islemci-ekran-karti-ve-bellek" module="system" />
  <Row
    id="pc.arama-cubugu"
    help={`${searchKey || 'Kısayol'} ile adada tek çubuk: hesap (15+3), Başlat menüsü uygulamaları, Zodyvel ayarları; hiçbirine uymazsa Enter tarayıcının kendi arama motoruyla arar. Tab ile Zody'ye sorarsın. Her şey yerel, sorgu kaydedilmez; Mağaza uygulamaları yok. Kısayol Kısayollar'dan değişir.`}
    checked={f.quickSearch}
    onchange={v => set('quickSearch', v)}
  >
    {#snippet below()}
      {#if f.quickSearch && !searchKey}
        <span class="warn">Kısayol atanmamış. <button type="button" class="link" onclick={() => go('kisayol')}>Kısayollar</button></span>
      {/if}
    {/snippet}
  </Row>
</Group>

{#if hasBattery}
  <Group title="Pil">
    {#if systemOn}
      <Row id="pc.bilgisayar-ekraninda-pil" checked={f.battery} onchange={v => set('battery', v)} />
    {/if}
    <Row id="pc.pil-bildirimleri" checked={f.batteryAlerts} onchange={v => set('batteryAlerts', v)} />
    <Row id="pc.sarj-ani" checked={f.chargeMoment} onchange={v => set('chargeMoment', v)} />
  </Group>
{/if}

<Group title="Dosyalar">
  <ModuleSwitch id="pc.dosya-rafi" module="shelf" />
  {#if shelfOn && !noAi(data.settings)}
    <Row id="pc.raftan-claudea-sor" checked={f.shelfAsk} onchange={v => set('shelfAsk', v)}>
      {#snippet below()}
        {#if f.shelfAsk && classic}
          <span class="warn">Yalnız Yeni görünümde. <button type="button" class="link" onclick={() => go('gorunum')}>Görünüm</button></span>
        {:else if f.shelfAsk && !f.writeScene}
          {@render needsWriting()}
        {/if}
      {/snippet}
    </Row>
    <Row id="pc.dosyayi-oturuma-birak" checked={f.fileDrop} onchange={v => set('fileDrop', v)}>
      {#snippet below()}
        {#if f.fileDrop && !f.writeScene}{@render needsWriting()}{/if}
      {/snippet}
    </Row>
  {/if}
</Group>

<Group title="Siteler">
  <Row id="pc.site-izle" checked={f.siteWatch} onchange={v => set('siteWatch', v)} />
  {#if f.siteWatch}
    <Row id="pc.izlenen-adresler" />
    <div class="sub"><SiteWatch /></div>
  {/if}
</Group>
