<script lang="ts">
  // Yan çentik: ekranın kenarındaki çıkıntı ve ondan açılan çekmece ya da ray. Yalnız widget'lar açıkken ve yerleri
  // çentikken vardır; öbür durumda tek satır, onu açan düğmeyle birlikte çizilir. Kenar çentiği kapalıyken çekmece
  // kısayolla açılmayı sürdürür, bu yüzden listesi ve kenarı burada kalır.
  import { onDestroy } from 'svelte';
  import ScreenMap, { type NotchAt } from '../ScreenMap.svelte';
  import { call } from '../../lib/ipc';
  import { motionLevel, osReducedMotion } from '../../lib/motion';
  import { data } from '../../lib/store.svelte';
  import { widgetModules, widgetOn } from '../../lib/parts';
  import type { DrawerKind, Features } from '../../lib/types';
  import type { WidgetId } from '../../widgets/model';
  import { AI_FACES, closed, OPENS, opens, SYSTEM_FACES } from '../../widgets/rail/kinds';
  import { NUB_HEIGHT } from '../../widgets/rail/layout';
  import { go, update } from '../state.svelte';
  import Group from '../ui/Group.svelte';
  import Looks from '../ui/Looks.svelte';
  import More from '../ui/More.svelte';
  import Row from '../ui/Row.svelte';
  import Seg from '../ui/Seg.svelte';
  import WidgetList from '../WidgetList.svelte';
  import { set, settleAt, watchScreens } from '../widgets.svelte';

  const f = $derived(data.settings.features);
  /** Widget'lar çentikte: çekmece var (kısayolla da açılır). */
  const drawer = $derived(f.widgets && !f.widgetsDesktop);
  const notchOn = $derived(drawer && f.widgetsEdge);
  const shortcut = $derived(data.settings.shortcuts.widgets);

  const STYLES: { id: Features['notchStyle']; name: string }[] = [{ id: 'slim', name: 'İnce' }, { id: 'shortcuts', name: 'Kısayollar' }];
  const SIDES: { id: Features['notchSide']; name: string }[] = [{ id: 'left', name: 'Sol' }, { id: 'right', name: 'Sağ' }];
  const SCOPES: { id: Features['drawerScope']; name: string }[] = [{ id: 'desktop', name: 'Yalnız masaüstünde' }, { id: 'everywhere', name: 'Bütün uygulamalarda' }];
  const AI = AI_FACES.map(([id, name]) => ({ id, name }));
  const SYSTEM = SYSTEM_FACES.map(([id, name]) => ({ id, name }));
  /** Resimde halkaların renkleri. */
  const RINGS = { ai: ['#f0977a', '#7aa8ff', 'var(--accent)'], system: ['#5b9cff', '#6fe3cf', '#ffc857'] };

  // ── Çentikte ne açılır ──
  /** Şimdi açılan: seçilenin modülü sonradan kapatıldıysa widget'lar. */
  const kind = $derived(opens(data.settings));
  /** AI ya da bilgisayar rayı açılıyor: çentik kısa ve noktalı, biçim ayarı beklemede (Rust notch.rs). */
  const rail = $derived(kind !== 'widgets');
  /** Modülü kapalı görünümler seçenek olmaz; nedeni ve açılacağı sayfa altta yazar. */
  const shut = $derived(closed(widgetModules(data.settings)));
  const kinds = $derived(OPENS.filter(o => !shut.some(s => s.id === o.id)));
  const opening = $derived.by(() => {
    if (kind === 'ai' && !f.planLimit) return 'Hangi AI çalışıyor, hangisi bekliyor. Kalan limiti de görmek için aç:';
    if (kind === 'ai') return 'Hangi AI çalışıyor, hangisi bekliyor, limitinden ne kaldı. Tıklayınca penceresi öne gelir.';
    if (kind === 'system') return 'İşlemci, ekran kartı ve bellek; kullanımı ve sıcaklığı. Yalnız çentik açıkken ölçülür.';
    return 'Widget kartlarının çekmecesi.';
  });

  let editing = $state(false);
  const toggle = (id: WidgetId, on: boolean) => void set('drawerList', on ? [...f.drawerList, id] : f.drawerList.filter(w => w !== id));

  // ── Yeri ──
  const map = watchScreens(() => notchOn);
  const glide = $derived(motionLevel(data.settings.island, osReducedMotion()) === 'full');
  /** Modelde ya da kaydırıcıda oynatılan çentik: gerçek çentik hemen izler, ayar bırakınca yazılır. */
  let bend = $state.raw<NotchAt | null>(null);
  let bendTimer: ReturnType<typeof setTimeout> | undefined;
  let frame = 0;
  const notchAt = $derived<NotchAt>(bend ?? { side: f.notchSide, y: f.notchY });
  /** Gerçek boyu (Rust notch.rs `Config::size`): ray 60, ince 124; Kısayollar'da açık modüllerin simgesi kadar. */
  const cells = $derived(f.notchStyle === 'shortcuts' ? (['todos', 'meters', 'music', 'water'] as const).filter(id => widgetOn(data.settings, id)).length : 0);
  const notchHeight = $derived(rail ? NUB_HEIGHT : cells ? 34 + 41.5 * cells : 124);

  function turn(at: NotchAt | null, how: 'live' | 'done' | 'soon'): void {
    clearTimeout(bendTimer);
    bend = at;
    if (!at) return show(null);
    if (how !== 'done') {
      cancelAnimationFrame(frame);
      frame = requestAnimationFrame(() => show(at));
    }
    if (how === 'soon') bendTimer = setTimeout(settle, 300);
    else if (how === 'done') void settle();
  }
  function show(at: NotchAt | null): void {
    cancelAnimationFrame(frame);
    if (notchOn) void call('widgets_notch_live', at ? { ...at } : {});
  }
  async function settle(): Promise<void> {
    const mine = bend;
    if (!mine) return;
    clearTimeout(bendTimer);
    cancelAnimationFrame(frame);
    await update(s => {
      s.features.notchSide = mine.side;
      s.features.notchY = mine.y;
    });
    if (bend !== mine) return;
    bend = null;
    show(null);
  }
  onDestroy(() => void settle());
</script>

{#if !drawer}
  <Group>
    <Row
      id="centik.yan-centigi-goster"
      title={f.widgets ? "Widget'lar şu an masaüstünde" : "Widget'lar kapalı"}
      text={f.widgets ? "Widget'lar masaüstündeyken kenarda çentik olmaz." : "Çentik widget'larla birlikte kapalı."}
    >
      <button type="button" class="btn" onclick={() => settleAt(false)}>{f.widgets ? 'Çentiğe taşı' : 'Aç ve çentiğe koy'}</button>
    </Row>
  </Group>
{:else}
  <Group>
    <Row
      id="centik.yan-centigi-goster"
      text={notchOn ? undefined : `Kapalıyken çekmeceyi yalnız ${shortcut || 'kısayol'} açar.`}
      help={`Her ekranın kenarında durur, üzerine gidince çekmece açılır, fareyi çekince kapanır. Tam ekranda gizlenir. Kapalıyken çekmeceyi yalnız ${shortcut || 'kısayol'} açar.`}
      checked={f.widgetsEdge}
      onchange={on => set('widgetsEdge', on)}
    />
    {#if notchOn}
      <Row id="centik.centikte-ne-acilsin" text={opening} wide>
        {#snippet below()}
          {#if kind === 'ai' && !f.planLimit}<button type="button" class="link" onclick={() => go('limit', 'limit.claude-limit-kartlari')}>Claude limit kartları</button>{/if}
          {#each shut as s (s.id)}
            <small>
              <strong>{s.name}:</strong>
              {s.why}
              <button type="button" class="link" onclick={() => go(s.id === 'system' ? 'pc' : 'ai')}>{s.id === 'system' ? 'Bilgisayar' : 'Yapay zekâ'}</button>
            </small>
          {/each}
        {/snippet}
        <Looks label="Çentikte ne açılsın" options={kinds} value={kind} onpick={id => set('drawerKind', id)} cols={3}>
          {#snippet pic(id: DrawerKind)}
            <rect x="114" y="21" width="6" height="28" rx="3" fill="var(--accent)" />
            <rect x="66" y="8" width="42" height="54" rx="8" fill="var(--pic)" />
            {#if id === 'widgets'}
              <rect x="72" y="14" width="30" height="12" rx="3" fill="var(--pic-2)" />
              <rect x="72" y="30" width="13" height="26" rx="3" fill="var(--pic-2)" />
              <rect x="89" y="30" width="13" height="26" rx="3" fill="var(--pic-2)" />
            {:else}
              {#each RINGS[id] as color, i (i)}
                <circle cx="80" cy={20 + i * 15} r="5" fill="none" stroke={color} stroke-width="2.4" />
                <rect x="90" y={18 + i * 15} width="13" height="4" rx="2" fill="var(--pic-2)" />
              {/each}
            {/if}
          {/snippet}
        </Looks>
      </Row>
      {#if __LOGO__}
        {#if kind === 'ai'}
          <Row id="centik.ai-gorunumu">
            <Seg label="AI görünümü" options={AI} value={f.railFace} onpick={id => set('railFace', id)} />
          </Row>
        {/if}
      {/if}
      {#if kind === 'system'}
        <Row id="centik.bilgisayar-gorunumu">
          <Seg label="Bilgisayar görünümü" options={SYSTEM} value={f.railSystemFace} onpick={id => set('railSystemFace', id)} />
        </Row>
      {/if}
      {#if !rail}
        <Row id="centik.bicim">
          <Seg label="Biçim" options={STYLES} value={f.notchStyle} onpick={id => set('notchStyle', id)} />
        </Row>
      {/if}
    {/if}
    <Row id="centik.cekmecedeki-widgetlar">
      <button type="button" class="btn" aria-expanded={editing} onclick={() => (editing = !editing)}>{editing ? 'Kapat' : 'Düzenle'}</button>
    </Row>
    {#if editing}
      <div class="sub">
        <button type="button" class="btn primary" onclick={() => call('widgets_edit', { target: 'drawer', on: true })}>Çekmeceyi düzenle</button>
        <WidgetList where="çekmece" list={f.drawerList} {toggle} />
      </div>
    {/if}
  </Group>

  <Group title="Yeri">
    <Row id="centik.kenar">
      <Seg label="Kenar" options={SIDES} value={notchAt.side} onpick={side => turn({ side, y: notchAt.y }, 'done')} />
    </Row>
    <Row id="centik.yukseklik">
      <input class="range" type="range" min="0" max="100" aria-label="Çentiğin yüksekliği, yukarıdan aşağıya" value={notchAt.y} oninput={e => turn({ side: notchAt.side, y: Number(e.currentTarget.value) }, 'live')} onchange={e => turn({ side: notchAt.side, y: Number(e.currentTarget.value) }, 'done')} />
      <output>%{Math.round(notchAt.y)}</output>
    </Row>
    {#if notchOn && map.list.length}
      <div class="sub">
        <ScreenMap screens={map.list} places={[]} mode="notch" selected={null} notch={{ ...notchAt, height: notchHeight }} {glide} select={() => {}} place={() => {}} remove={() => {}} {turn} say={() => {}} />
        <p class="hint">Renkli çentiği yukarı, aşağı ya da öbür kenara sürükle. Klavyede: çentiğe gel, ok tuşları.</p>
      </div>
    {/if}
    {#if notchOn}
      <Row
        id="centik.nerede-gorunsun"
        text={f.drawerScope === 'desktop' ? 'Ekranda açık pencere varken gizlenir, küçültünce geri gelir. Kısayol hep açar.' : 'Pencerelerin üstünde de durur, yalnız tam ekranda gizlenir.'}
      >
        <Seg label="Nerede görünsün" options={SCOPES} value={f.drawerScope} onpick={id => set('drawerScope', id)} />
      </Row>
    {/if}
  </Group>

  <More page="centik">
    <Row id="centik.cekmeceyi-sifirla">
      <button type="button" class="btn" disabled={!f.drawerPlaces.length} onclick={() => set('drawerPlaces', [])}>Sıfırla</button>
    </Row>
  </More>
{/if}

<style>
  .hint {
    margin: 10px 0 0;
    color: var(--text-3);
    font-size: var(--fs-12);
  }
  .sub > .btn {
    margin-bottom: 8px;
  }
</style>
