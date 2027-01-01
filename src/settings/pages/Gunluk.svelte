<script lang="ts">
  // Günlük: müzik, gün, modlar, su ve hava. "Günün" kümesi modül listesinden çizilir (rows/konu.ts DAILY).
  import { callOrThrow } from '../../lib/ipc';
  import { isOn, type ModuleId } from '../../lib/modules';
  import { widgetOn } from '../../lib/parts';
  import { data } from '../../lib/store.svelte';
  import type { Features } from '../../lib/types';
  import { DAILY } from '../rows/konu';
  import { go, update } from '../state.svelte';
  import Group from '../ui/Group.svelte';
  import ModuleSwitch from '../ui/ModuleSwitch.svelte';
  import Row from '../ui/Row.svelte';
  import Seg from '../ui/Seg.svelte';

  const f = $derived(data.settings.features);
  const on = (id: ModuleId) => isOn(data.settings, id);
  const set = <K extends keyof Features>(key: K, value: Features[K]) => update(s => (s.features[key] = value));

  const WATER_GOALS = ([6, 8, 10, 12] as const).map(id => ({ id, name: String(id) }));
  const WATER_EVERY = [
    { id: 60, name: '1 sa' },
    { id: 90, name: '1,5 sa' },
    { id: 120, name: '2 sa' },
  ] as const;
  const hours = (a: number, b: number) => Array.from({ length: b - a + 1 }, (_, i) => a + i);
  const clock = (h: number) => `${String(h % 24).padStart(2, '0')}:00`;

  // Yazılan şehir yalnız "Kaydet"te bir kez Open-Meteo'ya gider (koordinatı çözmek için); sonuç yuvarlanıp ayara yazılır.
  let cityDraft = $state('');
  let cityBusy = $state(false);
  let cityMsg = $state<{ ok: boolean; text: string } | null>(null);
  $effect(() => {
    cityDraft = f.weatherCity;
  });
  async function saveCity() {
    const name = cityDraft.trim();
    if (!name || cityBusy) return;
    cityBusy = true;
    cityMsg = null;
    try {
      const label = await callOrThrow<string>('weather_set_city', { city: name });
      cityMsg = { ok: true, text: `Seçildi: ${label}` };
    } catch (e) {
      cityMsg = { ok: false, text: String(e) };
    } finally {
      cityBusy = false;
    }
  }
</script>

<Group title="Müzik">
  <ModuleSwitch id="gunluk.muzik-ve-kontroller" module="music" />
  {#if on('music')}
    <Row id="gunluk.kapaktan-renk" checked={f.coverTint} onchange={v => set('coverTint', v)}>
      {#snippet below()}
        {#if f.coverTint && data.settings.appearance.look !== 'new'}
          <span class="warn">Yalnız Yeni görünümde. <button type="button" class="link" onclick={() => go('gorunum')}>Görünüm</button></span>
        {/if}
      {/snippet}
    </Row>
  {/if}
</Group>

<Group title="Günün">
  {#each DAILY as m (m.id)}
    <ModuleSwitch id={`gunluk.${m.id.toLowerCase()}`} module={m.id} />
    {#if m.id === 'today' && on('today')}
      <Row id="gunluk.sabah-notu" checked={f.morningNote} onchange={v => set('morningNote', v)} />
    {/if}
  {/each}
  <ModuleSwitch id="gunluk.modlar" module="modes" />
  {#if on('modes')}
    <Row id="gunluk.odak-modu" checked={f.focus} onchange={v => set('focus', v)} />
  {/if}
</Group>

<Group title="Su">
  <ModuleSwitch id="gunluk.su-ve-mola" module="water" />
  {#if on('water') || widgetOn(data.settings, 'water')}
    <Row id="gunluk.gunluk-hedef">
      <Seg label="Günlük hedef" options={WATER_GOALS} value={f.waterGoal} onpick={v => set('waterGoal', v)} />
    </Row>
    <Row id="gunluk.su-saatleri">
      <select class="pick" aria-label="Su saatlerinin başı" value={f.waterFrom} onchange={e => set('waterFrom', Number(e.currentTarget.value))}>
        {#each hours(5, 14) as h (h)}<option value={h}>{clock(h)}</option>{/each}
      </select>
      –
      <select class="pick" aria-label="Su saatlerinin sonu" value={f.waterTo} onchange={e => set('waterTo', Number(e.currentTarget.value))}>
        {#each hours(18, 24) as h (h)}<option value={h}>{clock(h)}</option>{/each}
      </select>
    </Row>
    <Row id="gunluk.en-sik">
      <Seg label="Su hatırlatması en sık" options={WATER_EVERY} value={f.waterEveryMin} onpick={v => set('waterEveryMin', v)} />
    </Row>
  {/if}
</Group>

<Group title="Hava">
  <ModuleSwitch id="gunluk.hava-durumu" module="weather" />
  {#if on('weather') || widgetOn(data.settings, 'weather')}
    <Row id="gunluk.sehir">
      {#snippet below()}
        {#if cityMsg}<span class={cityMsg.ok ? 'ok' : 'err'} role="status">{cityMsg.text}</span>
        {:else if !f.weatherCity}<span class="warn">Şehir seçilmedi; seçene kadar hava görünmez ve istek atılmaz.</span>{/if}
      {/snippet}
      <input class="tf" type="text" maxlength="60" placeholder="Şehir (ör. Ankara)" aria-label="Hava durumu şehri" bind:value={cityDraft} onkeydown={e => e.key === 'Enter' && saveCity()} />
      <button type="button" class="btn" disabled={cityBusy || !cityDraft.trim()} onclick={saveCity}>{cityBusy ? 'Aranıyor…' : 'Kaydet'}</button>
    </Row>
  {/if}
</Group>

<style>
  .ok {
    color: var(--green);
    font-size: var(--fs-12);
  }
</style>
