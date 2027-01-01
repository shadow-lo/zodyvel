<script lang="ts">
  // Bildirim ve ses: seslerin anahtarı ve seti, olay sesleri (kendi WAV dosyan), AI bildirimleri, Zody'nin dili.
  import { onMount } from 'svelte';
  import { call, callRaw } from '../../lib/ipc';
  import { noAi } from '../../lib/modules';
  import { data } from '../../lib/store.svelte';
  import type { Features, Settings, SoundCue } from '../../lib/types';
  import { update } from '../state.svelte';
  import Group from '../ui/Group.svelte';
  import More from '../ui/More.svelte';
  import Row from '../ui/Row.svelte';
  import Seg from '../ui/Seg.svelte';

  const CUES: { id: SoundCue; row: string; title: string }[] = [
    { id: 'attention', row: 'bildirim.onay-ya-da-soru-sesi', title: 'Onay ya da soru' },
    { id: 'done', row: 'bildirim.bitti-sesi', title: 'Bitti' },
    { id: 'error', row: 'bildirim.hata-sesi', title: 'Hata' },
    { id: 'timer', row: 'bildirim.zodymetre-ve-mod-sesi', title: 'Zodymetre ve mod' },
    { id: 'hello', row: 'bildirim.acilis-selami-sesi', title: 'Açılış selamı' },
  ];
  const PACKS = [{ id: 'zody', name: 'Zody' }, { id: 'windows', name: 'Windows' }] as const;
  const MINUTES = [{ id: 5, name: '5 dk' }, { id: 10, name: '10 dk' }, { id: 20, name: '20 dk' }] as const;
  const EVERY = [{ id: 60, name: '1 sa' }, { id: 120, name: '2 sa' }, { id: 240, name: '4 sa' }] as const;

  const f = $derived(data.settings.features);
  const island = $derived(data.settings.island);
  const sounds = $derived(data.settings.sounds);
  const ai = $derived(!noAi(data.settings));
  const set = <K extends keyof Features>(key: K, value: Features[K]) => update(s => (s.features[key] = value));

  /** Windows "Rahatsız etme" şu an açık mı (sayfa açılınca ve pencereye dönünce okunur). */
  let quiet = $state(false);
  const readQuiet = () => void call<boolean>('sound_quiet').then(q => (quiet = q ?? false));
  onMount(readQuiet);

  let errors = $state<Partial<Record<SoundCue, string>>>({});
  let picking: SoundCue | null = null;
  let input: HTMLInputElement;
  function pick(cue: SoundCue) {
    picking = cue;
    errors[cue] = undefined;
    input.value = '';
    input.click();
  }
  async function upload() {
    const cue = picking;
    const file = input.files?.[0];
    if (!cue || !file) return;
    try {
      const bytes = new Uint8Array(await file.arrayBuffer());
      data.settings = await callRaw<Settings>('sound_upload', bytes, { 'zodyvel-kind': cue, 'zodyvel-name': encodeURIComponent(file.name) });
    } catch (e) {
      errors[cue] = String(e);
    }
  }
</script>

<svelte:window onfocus={readQuiet} />

<Group title="Ses">
  <Row
    id="bildirim.sesler"
    help={data.settings.shortcuts.mute ? `${data.settings.shortcuts.mute} ya da tepsiden de kapatılır.` : 'Tepsiden de kapatılır.'}
    checked={island.sound}
    onchange={v => update(s => (s.island.sound = v))}
  />
  {#if island.sound}
    <Row id="bildirim.rahatsiz-etme-acikken-sustur" checked={sounds.respectQuiet} onchange={v => update(s => (s.sounds.respectQuiet = v))}>
      {#snippet below()}{#if quiet && sounds.respectQuiet}<span class="ok">Rahatsız etme şu an açık: sesler çalmıyor.</span>{/if}{/snippet}
    </Row>
    <Row id="bildirim.ses-seti">
      <Seg label="Ses seti" options={PACKS} value={sounds.pack} onpick={v => update(s => (s.sounds.pack = v))} />
    </Row>
  {/if}
</Group>

{#if ai}
  <Group title="AI bildirimleri">
    <Row id="bildirim.bitti-ve-hata-bildirimi" checked={island.flash} onchange={v => update(s => (s.island.flash = v))} />
    {#if island.flash}
      <Row id="bildirim.bitti-ozeti" checked={f.doneSummary} onchange={v => set('doneSummary', v)} />
    {/if}
    <Row id="bildirim.uzun-beklerse-hatirlat" checked={f.waitAlert} onchange={v => set('waitAlert', v)} />
    {#if f.waitAlert}
      <Row id="bildirim.kac-dakika-sonra">
        <Seg label="Hatırlatma süresi" options={MINUTES} value={f.waitAlertMin} onpick={v => set('waitAlertMin', v)} />
      </Row>
    {/if}
  </Group>
{/if}

<Group title="Zody">
  <Row id="bildirim.zodynin-dili" checked={f.warmNotices} onchange={v => set('warmNotices', v)} />
  <Row id="bildirim.zodyden-durtmeler" checked={f.nudges} onchange={v => set('nudges', v)} />
  {#if f.nudges}
    <Row id="bildirim.en-sik-aralik">
      <Seg label="Dürtme aralığı" options={EVERY} value={f.nudgeEveryMin} onpick={v => set('nudgeEveryMin', v)} />
    </Row>
  {/if}
</Group>

<More page="bildirim">
  {#if island.sound}
    {#each CUES as c (c.id)}
      {@const custom = sounds.custom[c.id]}
      <Row id={c.row}>
        <button class="btn" title="Dinle" aria-label="{c.title} sesini dinle" onclick={() => call('sound_preview', { kind: c.id })}>▶</button>
        <button class="btn" title="Kendi WAV dosyanı seç" onclick={() => pick(c.id)}>{custom ? 'Değiştir' : 'Dosya…'}</button>
        {#if custom}
          <button class="btn" title="Kendi sesini kaldır" aria-label="{c.title} için yüklenen sesi kaldır" onclick={() => update(s => delete s.sounds.custom[c.id])}>×</button>
        {/if}
        <input class="switch" type="checkbox" role="switch" aria-label={c.title} checked={sounds[c.id]} onchange={e => update(s => (s.sounds[c.id] = e.currentTarget.checked))} />
        {#snippet below()}
          {#if custom}<small class="mono" title={custom}>♪ {custom}</small>{/if}
          {#if errors[c.id]}<span class="err">{errors[c.id]}</span>{/if}
        {/snippet}
      </Row>
    {/each}
  {/if}
  {#if ai}
    <Row id="bildirim.sonuc-bekler" checked={f.resultHold} onchange={v => set('resultHold', v)} />
    <Row id="bildirim.diger-oturum-goz-atmasi" checked={f.otherGlance} onchange={v => set('otherGlance', v)} />
  {/if}
</More>

<input bind:this={input} type="file" accept=".wav,audio/wav,audio/x-wav" hidden onchange={upload} />

<style>
  .mono {
    overflow-wrap: anywhere;
  }
</style>
