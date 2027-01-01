<script lang="ts">
  // Açık adanın sekme ekranı (DERIN 4.4; eskiden Island.svelte'deki `view` parçası). Hem görünen içerik hem
  // ısıtma (Warm) bunu çizer. Sekme ekranları tembel yüklenir (tab-views.ts): kapalı modülün ekranı hiç indirilmez.
  import type { Tab } from '../../lib/island-machine';
  import { data } from '../../lib/store.svelte';
  import { hasSubRow } from '../levels';
  import IconBar from '../parts/IconBar.svelte';
  import TabsBar from '../parts/TabsBar.svelte';
  import { load as loadView, view as lazy } from '../lazy.svelte';
  import { barSource } from '../bar';
  import { hubOn, hub, sourceState } from '../../lib/sources.svelte';
  import type { IslandShell } from './shell.svelte';

  let { s, level, t, scene = '' }: { s: IslandShell; level: number; t: Tab; scene?: '' | 'write' | 'search' | 'profiles' } = $props();
  const r = $derived(s.router);
  const ctx = $derived(s.ctx);
  const detail = (id: string) => r.miniAction({ op: 'detail', session: id });
  // Karşılama Ekranı kartları yalnız o açılış ekranı seçiliyken ısıtılır; diğer temalarda parça hiç inmez.
  $effect(() => {
    if (s.welcome) void loadView('home');
  });
</script>

{#if scene === 'profiles'}
  <!-- Profil şeridi: simge çubuğu yok, yalnız küçük ekranlar. -->
  {@const Strip = lazy('profiles')}
  {#if Strip && s.strip}<Strip {s} shown={s.strip} />{/if}
{:else if s.compact && scene !== 'write' && (scene === 'search' || level === 1)}
  <!-- Sade: kısa çubuk ve tek küçük ekran (views/sade/). Her ekran kabuğu alır, yalnız kendi verisini okur. -->
  {@render compactBar(scene === 'search' ? 'search' : t)}
  {@const Small = lazy(scene === 'search' ? 'sadeSearch' : s.compactView(t))}
  {#if Small}<Small {s} {ctx} />{/if}
{:else if scene === 'search'}
  <!-- Arama çubuğu (F6): simge çubuğu ve mini AI'nın yerini alır. -->
  {@const Search = lazy('search')}
  {#if Search}<Search onclose={s.back} onsize={(h: number) => (s.searchH = h)} />{/if}
{:else if scene === 'write'}
  <!-- Yazma sahnesi simge çubuğunun ve mini AI'nın yerini alır. -->
  {@const Write = lazy('write')}
  {#if Write}<Write {ctx} onback={s.back} />{/if}
{:else}
  <!-- Sade B Ü1: üst çubuk her açık ekranda; uygulamalar sağında, alt sayfalar yalnız ayrıntıda ikinci satırda. -->
  {#if s.compact}
    {@render compactBar(t)}
  {:else if s.flat}
    <!-- T2 Sekmeler teması: tek sıra simge, grup ve alt sayfa yok. -->
    <TabsBar
      {ctx}
      tab={t}
      onsub={r.goSub}
      onsearch={s.searchOn ? () => s.send({ type: 'search' }) : undefined}
      oncycle={r.cycle}
      apps={s.pinApps}
      onlaunch={() => s.send({ type: 'outside' })}
      onmanage={() => s.pick('apps')}
    />
  {:else}
  <IconBar
    {ctx}
    tab={t}
    source={barSource(t)}
    onsub={r.goSub}
    canWrite={s.writeOn}
    mini={level === 1 && (t === 'ai' || t === 'cockpit')}
    subrow={hasSubRow(level as 1 | 2, t, s.layout)}
    apps={t === 'apps' ? [] : r.barApps}
    onlaunch={() => s.send({ type: 'outside' })}
    onmanage={() => s.pick('apps')}
    oncycle={r.cycle}
  />
  {/if}
  {#if t === 'cockpit' && level === 1}
    <!-- K3: Kokpit minisi. Onay varken ada yalnız onayı gösterir (kuyruk sayısıyla); yoksa "öne çıkan iş". -->
    {#if ctx.approvals.length}
      {@const Mini = lazy('miniAI')}
      {#if Mini}<Mini {ctx} scene={s.miniScene} dock={[]} onopen={r.approvalDetail} onmusic={() => r.goSub('music')} />{/if}
    {:else}
      {@const Peek = lazy('cockpitPeek')}
      {#if Peek}<Peek {ctx} setup={s.setupLeft} onmusic={() => r.goSub('music')} oninbox={() => s.pick('inbox')} onsetup={s.continueSetup} onopen={() => s.open()} />{/if}
    {/if}
  {:else if t === 'ai'}
    {#if level === 1 && s.homeCards}
      <!-- Sekmeler › Karşılama Ekranı: küçük Zody satırı ve en çok 4 kart (design/ana-ekran-kartlar.html A). -->
      {@const Home = lazy('home')}
      {#if Home}<Home
          {ctx}
          zdots={s.notch.dotsSlot ? { state: s.notch.dots.state, slot: s.notch.dotsSlot } : null}
          onopen={s.open}
          onmusic={() => r.goSub('music')}
          ontab={s.pick}
          onsession={detail}
        />{/if}
    {:else if level === 1 && s.menu && s.notch.dotsSlot}
      <!-- Karşılamada mini menü: Zody temasında küçük Kaynaklar menüsü (onay/uzaktan sahnesi miniAI'da kalır). -->
      {@const Menu = lazy('miniMenu')}
      {#if Menu}<Menu
          {ctx}
          zdots={{ state: s.notch.dots.state, slot: s.notch.dotsSlot }}
          strip={s.musicStrip}
          onopen={s.open}
          onmusic={() => r.goSub('music')}
          onsource={r.openSource}
          onsession={detail}
        />{/if}
    {:else if level === 1}
      {@const Mini = lazy('miniAI')}
      <!-- Z3: Zody/Saat'te ilk açılan alan: Dots'lu Zody, sahnenin tek işi ve altında kısa satırlar. -->
      {#if Mini}<Mini
          {ctx}
          scene={s.miniScene}
          dock={s.sceneDock}
          lines={s.glance}
          rows={s.rows}
          jobs={s.jobs}
          onjob={s.openJob}
          strip={s.musicStrip}
          zdots={s.notch.dotsSlot ? { state: s.notch.dots.state, slot: s.notch.dotsSlot } : null}
          onopen={s.open}
          onmusic={() => r.goSub('music')}
          onwrite={s.writeOn ? r.write : undefined}
          onsource={r.openSource}
          onsession={detail}
          ontab={s.pick}
          quick={Boolean(s.notch.dotsSlot)}
        />{/if}
    {:else if hub.detail && hubOn()}
      {@const Source = lazy('github')}
      {#if Source}<Source state={sourceState(hub.detail)} onback={r.closeSource} />{/if}
    {:else}
      {@const Detail = lazy('detailAI')}
      {#if Detail}<Detail {ctx} onwrite={s.writeOn ? r.write : undefined} />{/if}
    {/if}
  {:else if t !== 'github' && t !== 'more'}
    <!-- K11: sabit sekmeler tek ekrandır; hepsi ayrıntı kipinde çizilir. -->
    {@const Screen = lazy(t)}
    {#if Screen}
      {#if t === 'music'}
        <Screen {ctx} />
      {:else if t === 'today' || t === 'todos' || t === 'modes' || t === 'agenda' || t === 'meters'}
        <Screen {ctx} />
      {:else if t === 'mail'}
        <Screen state={sourceState('mail')} />
      {:else if t === 'cockpit'}
        <Screen {ctx} ontab={s.pick} onsession={detail} />
      {:else if t === 'context'}
        <Screen {ctx} ontab={s.pick} onwrite={s.writeOn ? () => r.write() : undefined} />
      {:else if t === 'inbox'}
        <Screen {ctx} onsession={detail} />
      {:else if t === 'clock'}
        <Screen {ctx} ontab={s.pick} onmail={hubOn() && data.settings.features.sourceMail ? r.openMail : undefined} />
      {:else if t === 'pc'}
        <Screen system={ctx.system} battery={ctx.battery} detail onopen={s.open} />
      {:else if t === 'zody'}
        <Screen detail onstarted={() => s.send({ type: 'leave' })} />
      {:else if t === 'apps'}
        <Screen onlaunch={() => s.send({ type: 'outside' })} />
      {:else if t === 'shelf'}
        <Screen {ctx} detail dropped={s.cursor.dropped} ondone={s.cursor.shelfOutDone} onask={r.askOn ? r.ask : undefined} />
      {/if}
    {/if}
  {/if}
{/if}

{#snippet compactBar(here: Tab | 'search')}
  <TabsBar {ctx} tab={t} compact={{ bar: s.sade.bar, here, home: s.atHome }} onsub={r.goSub} onmore={() => s.pick('more')} oncycle={r.cycle} onlaunch={() => s.send({ type: 'outside' })} onmanage={() => s.pick('apps')} />
{/snippet}
