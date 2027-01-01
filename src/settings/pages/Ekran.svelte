<script lang="ts">
  // Ekranım: ekranın durağan resmi. Parçaya tıklayınca ayar sayfası açılır. Resim ölçüm yapmaz; yalnız açık/kapalı ve
  // kenar bilgisini okur. Altta sık kullanılan ayarlar (asılları kendi sayfalarında).
  import { onMount, type Snippet } from 'svelte';
  import { call, on } from '../../lib/ipc';
  import { noAi, setNoAi } from '../../lib/modules';
  import { data } from '../../lib/store.svelte';
  import { layoutById } from '../../lib/theme';
  import Zody from '../../mascot/Zody.svelte';
  import Icon from '../Icon.svelte';
  import { pageOf, type Page } from '../pages';
  import { here } from '../profiles.svelte';
  import { go, setAutostart, ui, update } from '../state.svelte';
  import Group from '../ui/Group.svelte';
  import Row from '../ui/Row.svelte';

  const f = $derived(data.settings.features);
  // Dock'un ayarı kendi dosyasında (dock.json).
  type DockState = { prefs: { enabled: boolean } };
  let dock = $state(false);
  onMount(() => {
    void call<DockState>('dock_get').then(s => (dock = s?.prefs.enabled ?? false));
    return on<DockState>('dock://state', s => (dock = s.prefs.enabled));
  });

  const inNotch = $derived(f.widgets && !f.widgetsDesktop);
  const left = $derived(f.notchSide === 'left');
  const auto = $derived(ui.autostart);
</script>

{#snippet part(id: Page, on: boolean, inside: Snippet, cls = '', off = '(kapalı)')}
  <button class="pt p-{id} {cls}" class:off={!on} onclick={() => go(id)}>
    <span class="sh" aria-hidden="true">{@render inside()}</span>
    <span class="lb">{pageOf(id).name}{#if !on}<i>&nbsp;{off}</i>{/if}</span>
  </button>
{/snippet}
{#snippet island()}<Zody mood="idle" size={24} />{/snippet}
{#snippet cards()}<b>21:40</b><b>18°</b><b>Yapılacaklar</b>{/snippet}
{#snippet rings()}<i style:--c="var(--blue)"></i><i style:--c="var(--teal)"></i><i style:--c="var(--amber)"></i>{/snippet}
{#snippet ring()}<Icon name="ring" size={18} />{/snippet}
{#snippet tiles()}{#each { length: 10 } as _, i (i)}<s></s>{/each}{/snippet}
{#snippet apps()}{#each { length: 6 } as _, i (i)}<s></s>{/each}{/snippet}

<div class="mon">
  {@render part('ada', true, island)}
  {@render part('widget', f.widgets && f.widgetsDesktop, cards, left ? 'right' : '', inNotch ? '(yan çentikte)' : '(kapalı)')}
  {@render part('centik', inNotch && f.widgetsEdge, rings, left ? 'left' : '')}
  {@render part('cember', f.ringMenu, ring)}
  {@render part('baslat', data.settings.start?.enabled ?? false, tiles)}
  {@render part('dock', dock, apps)}
</div>

<Group title="Sık kullanılanlar">
  {#if here()}<Row id="profil.profillerim" title="Profil" text={here()!.name} to="profil" />{/if}
  <Row id="gorunum.tema" text={layoutById(data.settings.appearance.layout).name} to="gorunum" />
  <Row id="bildirim.sesler" checked={data.settings.island.sound} onchange={v => update(s => (s.island.sound = v))} />
  <Row id="ai.yapay-zeka-kullan" checked={!noAi(data.settings)} onchange={v => update(s => setNoAi(s, !v))} />
  <Row
    id="sistem.windows-ile-baslat"
    text={auto?.available ? undefined : 'Geliştirme sürümünde kapalı'}
    disabled={!auto?.available}
    checked={auto?.enabled ?? false}
    onchange={v => setAutostart(v)}
  >
    {#snippet below()}{#if ui.autostartError}<span class="warn">{ui.autostartError}</span>{/if}{/snippet}
  </Row>
</Group>

<style>
  .mon {
    position: relative;
    container-type: inline-size;
    aspect-ratio: 16 / 9;
    margin-bottom: 20px;
    border-radius: 14px;
    background: radial-gradient(120% 90% at 50% 115%, color-mix(in srgb, var(--accent) 42%, #10111a), #0f1018 70%);
    box-shadow: inset 0 0 0 1px var(--wa-10);
  }
  .pt {
    position: absolute;
    border-radius: 12px;
    color: #e8e8ec;
    transition: transform 0.18s var(--ease);
  }
  .pt:hover {
    transform: scale(1.03);
  }
  .sh {
    position: absolute;
    inset: 0;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: min(6px, 0.88cqw);
    overflow: hidden;
    border-radius: inherit;
    background: #050508;
    box-shadow:
      0 0 0 1px var(--wa-16),
      0 8px 24px var(--ka-40);
  }
  .pt:hover .sh,
  .pt:focus-visible .sh {
    box-shadow: 0 0 0 2px var(--accent);
  }
  .lb {
    position: absolute;
    font-size: var(--fs-13);
    font-weight: 600;
    white-space: nowrap;
    text-shadow: 0 1px 6px #000;
  }
  .lb i {
    color: #b1b6c4;
    font-style: normal;
    font-weight: 400;
  }
  .off .sh {
    background: var(--ka-25);
    box-shadow: inset 0 0 0 1.5px var(--wa-20);
  }
  .off .sh > :global(*) {
    opacity: 0.3;
  }
  s {
    flex: none;
    width: min(15px, 2.2cqw);
    aspect-ratio: 1;
    border-radius: 4px;
    background: #2b2d38;
  }

  .p-ada {
    left: 36%;
    top: 0;
    width: 28%;
    height: 10.5%;
  }
  .p-ada .sh {
    border-radius: 0 0 16px 16px;
  }
  .p-ada .lb {
    top: calc(100% + 6px);
    left: 0;
    right: 0;
    text-align: center;
  }

  .p-centik {
    right: 0;
    top: 33%;
    width: 3.4%;
    height: 27%;
  }
  .p-centik .sh {
    flex-direction: column;
    border-radius: 9px 0 0 9px;
  }
  .p-centik .sh i {
    width: 10px;
    height: 10px;
    border: 2px solid var(--c);
    border-radius: 50%;
  }
  .p-centik .lb {
    right: calc(100% + 9px);
    top: 50%;
    transform: translateY(-50%);
  }
  .p-centik.left {
    left: 0;
    right: auto;
  }
  .p-centik.left .sh {
    border-radius: 0 9px 9px 0;
  }
  .p-centik.left .lb {
    left: calc(100% + 9px);
    right: auto;
  }

  .p-widget {
    left: 6.5%;
    top: 15%;
    width: 23%;
    height: 31%;
  }
  .p-widget.right {
    left: auto;
    right: 6.5%;
  }
  .p-widget .sh,
  .p-widget:hover .sh,
  .p-widget:focus-visible .sh {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 7px;
    overflow: visible;
    background: none;
    box-shadow: none;
  }
  .p-widget b {
    display: grid;
    place-items: center;
    height: 100%;
    min-width: 0;
    overflow: hidden;
    border-radius: 9px;
    background: #0b0c11;
    box-shadow: 0 0 0 1px var(--wa-14);
    color: #b1b6c4;
    font-size: var(--fs-12);
  }
  .p-widget b:last-child {
    grid-column: span 2;
  }
  .p-widget:hover b,
  .p-widget:focus-visible b {
    box-shadow: 0 0 0 2px var(--accent);
  }
  .p-widget .lb {
    top: calc(100% + 7px);
    left: 0;
  }

  .p-cember {
    left: 43.5%;
    top: 33%;
    width: 13%;
    aspect-ratio: 1;
    border-radius: 50%;
  }
  .p-cember .lb {
    top: calc(100% + 5px);
    left: 50%;
    transform: translateX(-50%);
  }

  .p-baslat {
    left: 6.5%;
    bottom: 14.5%;
    width: 23%;
    height: 19%;
  }
  .p-baslat .sh {
    flex-wrap: wrap;
    align-content: center;
    padding: 10px;
  }
  .p-baslat .lb,
  .p-dock .lb {
    left: calc(100% + 10px);
    top: 50%;
    transform: translateY(-50%);
  }

  .p-dock {
    left: 32%;
    right: 32%;
    bottom: 2.5%;
    height: 9%;
  }
  .p-dock s {
    width: 17px;
    height: 17px;
    border-radius: 5px;
  }
  .p-dock s:first-child {
    background: var(--accent);
  }
</style>
