<script lang="ts">
  // Canlı çentik (Faz 4; eskiz design/eskiz-paket2.html §8–9, lib/live.ts; 9 Kasım 22:38, 22:50).
  // Sade B Ç1 "tek hap, ince alt çizgi" (Kullanıcı seçimi 30.11.2026; design/sade-B-ust-cubuk-karsilama.html):
  // · Tek hap: Zody hapın içinde (ayrı Zody kutusu kalktı), gözleri durum renginde; yazı görevin adı, süre gri.
  // · Müzik ve sayaç ayrı baloncuk değil, aynı hapın sağında küçük simge; her biri basınca kendi sekmesini açar,
  //   fareyle gelince (ara boy kipinde) o hap genişleyip ayrıntıyı yazar.
  // · Durum rengi yalnız gözlerde ve hapın altındaki 2 px düz çizgide; çizgi durum değişince bir kez soldan
  //   dolar, sonra durur. Eski akan kesik çerçeve (sonsuz animasyon) kalktı.
  // Hareket yalnız transform/opacity. Boştaki Zody ve durağan haplar hiç kıpırdamaz.
  import type { Snippet } from 'svelte';
  import Zody from '../../mascot/Zody.svelte';
  import { leftText } from '../../lib/notice-card';
  import { seconds, tickSeconds } from '../../lib/seconds.svelte';
  import { agentColor } from '../../lib/format';
  import { MINI_SIZE, type LiveItem, type MiniKind, type NotchTarget, type NotchView } from '../../lib/live';
  import type { ZodyMood } from '../../lib/types';
  import ModeGlyph from './ModeGlyph.svelte';
  import Ring from './Ring.svelte';
  import ZodyDots from './ZodyDots.svelte';
  import { NOTCH_DOTS, type DotState } from '../../lib/dots';
  import type { DotsSlot } from '../../lib/theme';
  import { led } from '../../lib/pixel';
  import { usePixel } from '../../lib/pixel-look';
  import Px from './Px.svelte';
  import PrivacyDot from './PrivacyDot.svelte';
  import type { PrivacyState } from '../../lib/privacy';

  interface Props {
    view: NotchView;
    /** Genişlemiş (ara boy) hapın anahtarı: süren etkinliğin key'i ya da 'notice'. */
    peekKey?: string | null;
    /** Müzik kapağı (data: adresi); yoksa renkli kare. */
    art?: string | null;
    /** Baloncuklar dahil doğal genişlik (ölçülür; ada bu genişliğe göre kırpılır). */
    width?: number;
    reduce?: boolean;
    onopen: (target: NotchTarget) => void;
    /** Fare bir hapa geldi (null: çentikten çıktı). */
    onhover: (target: NotchTarget | null) => void;
    /** Ara boydaki Zodymetre/mod düğmeleri (hangi hap olduğu `item`'da: meterId ya da mod). */
    ontimer?: (op: 'start' | 'pause' | 'add', item: LiveItem) => void;
    onmusic?: (action: 'toggle' | 'next' | 'prev') => void;
    /** Müzik ara boyunda kaynak adına (Chrome, Spotify) tıklanınca: çalan uygulamaya / sekmeye geçer. */
    onsource?: () => void;
    /** Açık hap mini pencere mi (Faz 9) ve boyu; içeriği `minipane` çizer (Island, NotchMini). */
    mini?: MiniKind | null;
    miniH?: number;
    minipane?: Snippet<[LiveItem | 'notice']>;
    /** Rahatsız etme açıkken sırada bekleyen bildirim sayısı (boştaki hapta yazar). */
    parked?: number;
    /** Sekmeler teması: AI hapında proje adı ve ne yaptığı birlikte yazar (diğer temalarda yalnız görevin adı). */
    named?: boolean;
    /** Kokpit (K2): oturum başına nokta (durum rengi, en acil solda); tek oturumda boş. */
    dots?: string[];
    /** Kokpit (K2): ada kapalıyken biten iş sayısı; 0: rozet yok. */
    away?: number;
    /** Kokpit kurulum listesi yarıda: mor nokta (göz atmada "Kuruluma devam et"). */
    setup?: boolean;
    /** Zody Dots (Z2): temada yeri varsa hapta Zody'nin yüzü noktalarla birlikte çizilir; null: eski tek yüz. */
    zdots?: { state: DotState; slot: DotsSlot; limits: readonly (number | null)[] } | null;
    /** Mikrofon ve kamera noktası; null: kullanım yok. */
    pv?: PrivacyState | null;
    /** Fare noktaya geldi ya da noktadan çıktı. */
    onpv?: (inside: boolean) => void;
  }
  let { view, peekKey = null, art = null, width = $bindable(0), reduce = false, onopen, onhover, ontimer, onmusic, onsource, mini = null, miniH = 0, minipane, named = false, parked = 0, dots = [], away = 0, setup = false, zdots = null, pv = null, onpv }: Props = $props();
  const px = usePixel();
  const miniStyle = $derived(mini ? `width:${MINI_SIZE[mini].w}px;height:${miniH}px` : undefined);

  const MOOD_TONE: Partial<Record<ZodyMood, string>> = {
    attention: 'var(--amber)',
    done: 'var(--green)',
    error: 'var(--red)',
    idle: 'var(--accent)',
    sleep: 'var(--text-3)',
  };
  const tone = (item: LiveItem) =>
    item.kind === 'working'
      ? agentColor(item.tool ?? '')
      : item.kind === 'timer'
        ? item.color || 'var(--accent-soft)'
        : item.kind === 'mode'
          ? item.color || 'var(--accent)'
          : 'var(--coral)';
  const notice = $derived(view.notice);
  const lead = $derived(view.lead);
  /** Küçültülmüş onayın karar süresi; saniye sayacı yalnız o hap görünürken. */
  const until = $derived(notice?.small?.until ?? null);
  $effect(() => {
    if (until !== null) return tickSeconds();
  });
  const noticeTone = $derived(notice ? (MOOD_TONE[notice.mood] ?? 'var(--amber)') : 'transparent');
  /** Sade B Ç1: durum rengi yalnız gözlerde ve hapın altındaki 2 px çizgide. AI çalışırken durum rengi (aracın
   *  rengi değil); müzik, Zodymetre ve modun durum rengi yok (çizgi yok, gözler nötr). */
  const statusTone = (item: LiveItem): string | null => (item.kind === 'working' ? 'var(--st-working)' : null);
  /** Hapın sağındaki küçük simgeler (eski ayrı baloncuklar): ana hap varken ve hiçbiri genişlemişken. */
  const openBubble = $derived(view.bubbles.find(b => b.key === peekKey) ?? null);
  const inline = $derived((lead !== null || notice !== null) && openBubble === null);
  /** 7.12.2026: hap ikiye bölünür. Soldaki Zody Dots AI'nın yeri (fareyle gelince AI görünümü: çalışan
   *  oturum varsa onun mini penceresi/ara boyu, yoksa ada AI sekmesinde açılır); sağı hapın kendisi (müzik,
   *  Zodymetre, mod). AI hapının kendisinde bölme yok, bütün hap zaten AI. */
  const split = $derived(zdots !== null && notice === null && lead !== null && lead.kind !== 'working');
  /** 17.12.2026: AI gerçekten bir şey yapmıyorsa (ya da AI kullanılmıyorsa) solda yalnız gözler; tıklayınca ada
   *  olduğu gibi açılır (AI ya da müzik sekmesine zorlamaz). Noktalar ve AI hedefi yalnız AI çalışırken. */
  const aiLive = $derived(zdots !== null && NOTCH_DOTS.has(zdots.state));
  const aiTarget = $derived<NotchTarget>(aiLive ? (view.bubbles.find(b => b.kind === 'working') ?? 'ai') : 'home');
  /** Sağdaki küçük simgeler; bölünmüş hapta çalışan AI zaten soldaki noktalarda, ayrıca simge çizilmez. */
  const sideBubbles = $derived(split ? view.bubbles.filter(b => b.kind !== 'working') : view.bubbles);
  const LABEL: Record<LiveItem['kind'], string> = { timer: 'Zodymetre', mode: 'Modlar', working: 'AI ayrıntısı', music: 'Müzik' };
  const GO: Record<LiveItem['kind'], string> = { timer: 'Bugün', mode: 'Modlar', working: 'AI', music: 'Müzik' };
  /** Zodymetre ve mod ara boyda adının yanında süresini yazar, düğmeleri vardır. */
  const clocked = (item: LiveItem) => item.kind === 'timer' || item.kind === 'mode';
  /** Ara boyda sığmayan başlık (4.12.2026): sınırda "…" ile biter; panel açıkken bir kez ölçülür,
   *  taşıyorsa birkaç tur yavaşça kayıp başa döner ve durur (yalnız transform; boşta iş yok). */
  function marquee(el: HTMLElement, _text: string) {
    const measure = () => {
      const over = Math.max(0, el.scrollWidth - el.clientWidth);
      el.style.setProperty('--shift', `-${over + 14}px`);
      el.style.setProperty('--run', `${Math.min(9, Math.max(2.5, over / 30))}s`);
      el.classList.toggle('long', over > 0);
    };
    requestAnimationFrame(measure);
    return {
      update() {
        el.classList.remove('long');
        requestAnimationFrame(measure);
      },
    };
  }
</script>

<!-- Ç1 alt çizgisi: durum değişince (anahtar) soldan bir kez dolar, sonra durur. Akan kesik çizgi kalktı. -->
{#snippet line(key: string, color: string)}
  {#key key}<span class="line" style:--k={color} aria-hidden="true"></span>{/key}
{/snippet}

<!-- Ç1: müzik ve sayaç ayrı baloncuk değil, ana hapın sağında küçük simge; her biri kendi sekmesini açar,
     fareyle gelince (ara boy kipinde) o hap genişler. -->
{#snippet extras()}
  {#if inline && sideBubbles.length}
    <span class="vs" aria-hidden="true"></span>
    {#each sideBubbles as item (item.key)}
      <button class="mini-ic" style:--k={tone(item)} aria-label={LABEL[item.kind]} title={`${LABEL[item.kind]} · ${item.title}`} onclick={() => onopen(item)} onmouseenter={() => onhover(item)}>
        {@render icon(item, 14)}
      </button>
    {/each}
  {/if}
{/snippet}

<!-- Kokpit: hapın sağında oturum noktaları ve sen yokken biten iş sayısı. Durağan; yalnız yeni rozet bir kez belirir. -->
{#snippet sessions()}
  {#if dots.length || away > 0 || setup}
    <span class="ses" aria-label={away > 0 ? `${dots.length} oturum, ${away} iş bitti` : `${dots.length} oturum`}>
      {#each dots as c, i (i)}<i style:--d={c}></i>{/each}
      {#if away > 0}{#key away}<b class="away">{away}</b>{/key}{/if}
      {#if setup}<i class="todo" title="Kuruluma devam et" aria-label="Kurulum yarıda"></i>{/if}
    </span>
  {/if}
{/snippet}

<!-- Mikrofon ve kamera noktası: hapın sağ ucunda, kendi fare alanı var (kart açar; tıklama hapınkiyle aynı). -->
{#snippet privacyDot(target: NotchTarget, bare = false)}
  {#if pv}
    {#if !bare}<span class="vs" aria-hidden="true"></span>{/if}
    <button class="pv" onclick={() => onopen(target)} onmouseenter={() => onpv?.(true)} onmouseleave={() => onpv?.(false)}><PrivacyDot tone={pv} /></button>
  {/if}
{/snippet}

{#snippet zodyDots(face: number)}
  {#if zdots}<ZodyDots state={zdots.state} slot={zdots.slot} limits={zdots.limits} {face} live dots={aiLive} />{/if}
{/snippet}

{#snippet icon(item: LiveItem, size: number)}
  {#if item.kind === 'timer'}
    <Ring ratio={item.ratio ?? 0} {size} stroke={size > 30 ? 4 : 3.5} color={item.color || 'var(--accent)'} />
  {:else if item.kind === 'mode'}
    <ModeGlyph icon={item.icon ?? 'star'} color={item.color || 'var(--accent)'} {size} />
  {:else if item.kind === 'working'}
    <Zody mood="working" size={size + 6} bare eyeColor="var(--st-working)" />
  {:else}
    <span class="cover" style:width="{size}px" style:height="{size}px">{#if art}<img src={art} alt="" />{/if}</span>
  {/if}
{/snippet}

{#snippet eq(on: boolean)}
  <span class="eq" class:on aria-hidden="true"><i style="--i:0;--s:.55"></i><i style="--i:1;--s:1"></i><i style="--i:2;--s:.45"></i><i style="--i:3;--s:.85"></i></span>
{/snippet}

<!-- Ara boy: hapın yerine genişleyen panel. -->
{#snippet wide(over: string, title: string, detail: string, mono: boolean, time: string, go: string, big: Snippet, extra: Snippet | null, src = '')}
  <span class="big">{@render big()}</span>
  <span class="txt">
    {#if src && onsource}
      <!-- Kaynak (Chrome, Spotify): tıklayınca medyanın çaldığı açık uygulamaya / sekmeye geçer. -->
      <small class="from">{#if over}{over}<i>·</i>{/if}<button class="src" title={`${src} penceresine geç`} onclick={onsource}>{src}<Px name="ne" size={7}><svg viewBox="0 0 24 24" aria-hidden="true"><path d="M9 6h9v9M18 6L7 17" /></svg></Px></button></small>
    {:else if over && over !== title}<small>{over}</small>{/if}
    <b><span class="tt" use:marquee={title}><span class="run">{title}</span></span>{#if detail}<span class="dt2" class:mono>{detail}</span>{/if}</b>
    {#if extra}{@render extra()}{/if}
  </span>
  <span class="rt">
    {#if time}<b class="tm" {...led(!!px?.on, time)}>{time}</b>{/if}
    <span class="go">Tıkla: {go}</span>
  </span>
{/snippet}

{#snippet pill(item: LiveItem, wideMain: boolean)}
  {@const open = peekKey === item.key}
  <!-- Başka bir hap genişlemişken geniş hap da baloncuk boyuna iner: çentik pencereye sığar. -->
  {@const main = wideMain && !peekKey}
  {@const asMini = open && mini !== null && minipane !== undefined}
  {@const st = statusTone(item)}
  <div class="pill" class:pvd={main && pv} class:bub={!main && !open} class:open class:mini={asMini} class:short={main && !open && Boolean(item.short) && !((named || item.hold) && item.doing)} style:--k={tone(item)} style={asMini ? miniStyle : undefined} role="presentation" onmouseenter={() => onhover(item)}>
    <!-- Fare soldaki AI bölgesinden (ya da sağdaki küçük simgelerden) hapa dönünce de bu hap hedef olur. -->
    <button class="hit" onclick={() => onopen(item)} onmouseenter={() => onhover(item)} aria-label={LABEL[item.kind]} title={main || open ? undefined : `${LABEL[item.kind]} · ${item.title}`}></button>
    {#if asMini && minipane}
      {@render minipane(item)}
    {:else if open}
      {#snippet bigIcon()}{@render icon(item, 46)}{/snippet}
      {#snippet extra()}
        {#if item.kind === 'working' && item.steps?.length}
          <span class="steps">
            {#each item.steps as s, i (i)}<i class={s}></i>{/each}
            <span>{item.stepNo}. adım</span>
          </span>
        {:else if clocked(item) && ontimer}
          <span class="btns">
            <button class="btn" onclick={() => ontimer(item.running ? 'pause' : 'start', item)}>{item.running ? 'Duraklat' : 'Sürdür'}</button>
            {#if !item.endless}<button class="btn" onclick={() => ontimer('add', item)}>+5 dk</button>{/if}
          </span>
        {:else if item.kind === 'music'}
          <span class="steps">{@render eq(Boolean(item.running))}</span>
          {#if onmusic}
            <span class="btns mctl">
              <button class="mc" title="Önceki" aria-label="Önceki" onclick={() => onmusic('prev')}>
                <Px name="prev"><svg viewBox="0 0 24 24"><path d="M7 5v14M19 5L9 12l10 7z" /></svg></Px>
              </button>
              <button class="mc pp" title={item.running ? 'Duraklat' : 'Oynat'} aria-label={item.running ? 'Duraklat' : 'Oynat'} onclick={() => onmusic('toggle')}>
                {#if item.running}
                  <Px name="pause"><svg viewBox="0 0 24 24"><rect x="6" y="5" width="4" height="14" rx="1" /><rect x="14" y="5" width="4" height="14" rx="1" /></svg></Px>
                {:else}
                  <Px name="play"><svg viewBox="0 0 24 24"><path d="M7 4l13 8-13 8z" /></svg></Px>
                {/if}
              </button>
              <button class="mc" title="Sonraki" aria-label="Sonraki" onclick={() => onmusic('next')}>
                <Px name="next"><svg viewBox="0 0 24 24"><path d="M17 5v14M5 5l10 7-10 7z" /></svg></Px>
              </button>
            </span>
          {/if}
        {/if}
      {/snippet}
      {@render wide(
        item.kind === 'music' && onsource && item.over !== 'Müzik' ? item.detail : item.kind === 'music' && item.detail ? `${item.detail} · ${item.over}` : item.over,
        clocked(item) && !px?.on ? `${item.title} · ${item.time}` : item.title,
        item.kind === 'timer' || item.kind === 'music' ? '' : item.kind === 'mode' ? (item.detail === 'modu' ? '' : item.detail) : item.detail,
        item.mono,
        item.kind === 'working' || (clocked(item) && px?.on) ? item.time : '',
        GO[item.kind],
        bigIcon,
        extra,
        item.kind === 'music' && item.over !== 'Müzik' ? item.over : '',
      )}
    {:else}
      {#if main && zdots && split}
        <!-- Bölünmüş hap: Zody ve noktaları AI bölgesi (kendi tıklaması ve fareyle gelişi), sağ taraf hapın kendisi. -->
        <button class="ic zone" aria-label={aiLive ? 'AI' : 'Adayı aç'} title={aiTarget === 'home' ? 'Adayı aç' : typeof aiTarget === 'string' ? 'AI' : `AI · ${aiTarget.short ?? aiTarget.title}`} onclick={() => onopen(aiTarget)} onmouseenter={() => onhover(aiTarget)}>{@render zodyDots(21)}</button>
        <span class="vs" aria-hidden="true"></span>
      {:else if main && zdots}
        <!-- Z2: Zody'nin yüzü ve noktaları; AI hapında ayrıca çalışan Zody simgesi çizilmez. -->
        <span class="ic">{@render zodyDots(21)}</span>
      {:else if main && item.kind !== 'working'}
        <!-- Ç1: Zody hapın içinde (ayrı kutu yok); durum yoksa gözler nötr. -->
        <span class="ic"><Zody mood="idle" size={21} bare eyeColor="var(--text-2)" /></span>
      {/if}
      {#if !(main && zdots && item.kind === 'working')}<span class="ic">{@render icon(item, 17)}</span>{/if}
      {#if main && (named || item.hold) && item.doing}
        <b class="who" class:job={item.hold}>{item.who}</b><span class="dt clip">{item.doing}</span>
        {#if item.time}<span class="tm" {...led(!!px?.on, item.time, 1)}>{item.time}</span>{/if}
      {:else if main && item.short}
        <!-- Tek kısa satır (AI: görevin adı); fiil, dosya adı ve sanatçı fareyle açılan ara boyda. -->
        <b class="clip">{item.short}</b>
        {#if item.kind === 'music'}{@render eq(Boolean(item.running))}{:else if item.time}<span class="tm" {...led(!!px?.on, item.time, 1)}>{item.time}</span>{/if}
      {:else if main}
        <b>{item.title}</b>
        {#if item.detail}<span class="dt" class:mono={item.mono}>{item.detail}</span>{/if}
        {#if item.kind === 'music'}{@render eq(Boolean(item.running))}{:else if item.time}<span class="tm" {...led(!!px?.on, item.time, 1)}>{item.time}</span>{/if}
      {:else if clocked(item)}
        <span class="tm" {...led(!!px?.on, item.time, 1)}>{item.time}</span>
      {/if}
      {#if main}{@render sessions()}{@render extras()}{@render privacyDot(item)}{/if}
    {/if}
    {#if st && !asMini}{@render line(`${item.key}:${item.mood}`, st)}{/if}
  </div>
{/snippet}

<div class="notch">
  <div class="row" bind:clientWidth={width} role="presentation" onmouseleave={() => onhover(null)}>
    {#if openBubble}
      <!-- Sağdaki küçük simgelerden biri ara boya genişledi: yalnız o hap görünür. -->
      {@render pill(openBubble, false)}
    {:else if notice}
      <!-- Buraya yalnız gösterimi bitmiş bildirim gelir (yeni gelen kart olur, NoticeStage): bekleyen sonuç yazısıyla,
           diğerleri yalnız gözlerle durur. -->
      {@const quiet = !notice.held && !notice.small && !notice.denied}
      {#if quiet}
        <!-- Hap yalnız gözler: müzik/sayaç ayrı küçük hap olarak solda kalır. -->
        {#each view.bubbles as item (item.key)}{@render pill(item, false)}{/each}
      {/if}
      <div class="pill" class:pvd={pv} class:quiet style:--k={noticeTone} role="presentation" onmouseenter={() => onhover('notice')}>
        <button class="hit" onclick={() => onopen('notice')} onmouseenter={() => onhover('notice')} aria-label="Aç"></button>
        <span class="ic">{#if zdots && !quiet && !notice.small && !notice.denied}{@render zodyDots(21)}{:else}<Zody mood={notice.mood} size={21} bare />{/if}</span>
        {#if notice.small}
          <!-- Küçültülmüş onay: kimin beklediği ve kalan karar süresi. -->
          <b class="say1">{notice.title}</b>
          {#if until !== null}<span class="tm">{leftText(until, seconds.now)}</span>{/if}
          {#if notice.more > 0}<span class="plus">+{notice.more}</span>{/if}
        {:else if (notice.held && !peekKey) || notice.denied}
          <b class="say1">{notice.title}</b>
          {#if notice.detail}<span class="dt"><i class="sep">·</i>{notice.detail}</span>{/if}
          {#if notice.more > 0}<span class="plus">+{notice.more}</span>{/if}
        {/if}
        {#if !quiet}{@render sessions()}{@render extras()}{/if}
        {@render privacyDot('notice', quiet)}
      </div>
    {:else if lead}
      {@render pill(lead, true)}
    {:else}
      {#each view.bubbles as item (item.key)}
        {@render pill(item, false)}
      {/each}
      {#if view.idle}
        <!-- Her zaman açık ada: yalnız Zody'nin gözleri; hiç kıpırdamaz. -->
        <div class="pill" class:pvd={pv} class:quiet={!parked} role="presentation" onmouseenter={() => onhover('idle')}>
          <button class="hit" onclick={() => onopen('idle')} onmouseenter={() => onhover('idle')} aria-label="Adayı aç"></button>
          <!-- Z2: bu 15 px'lik hapta Dots yok (beklerken noktalar zaten durağan); uykuda gözler kapanır. -->
          <span class="eyes"><Zody mood={zdots?.state === 'uyku' ? 'sleep' : 'idle'} size={26} bare /></span>
          {#if parked}<span class="dt">{parked} sırada</span>{/if}
          {@render privacyDot('idle', !parked)}
        </div>
      {/if}
    {/if}
  </div>
</div>


<style>
  /* Hapların arkası saydam: ada çentikteyken zemini haplar kendisi çizer (Island .bare). */
  .notch {
    position: relative;
    width: 100%;
    height: 100%;
    display: flex;
    justify-content: center;
  }
  .row {
    width: max-content;
    height: 100%;
    display: flex;
    align-items: flex-start;
    gap: 8px;
  }
  /* Küçük çentik (4.12.2026): eski 36 px hap pencere düğmelerini ve sekmeleri örtüyordu, her ölçü
     ~%75'e indi (36→27 px). Ara boy ve mini pencere aynı kaldı. */
  .pill {
    position: relative;
    height: 27px;
    display: flex;
    align-items: center;
    gap: 7px;
    max-width: 330px;
    padding: 0 12px 0 8px;
    white-space: nowrap;
    background: #000;
    border-radius: calc(14px * var(--top-r, 0)) calc(14px * var(--top-r, 0)) 14px 14px;
    overflow: hidden;
  }
  /* AI çalışıyor / müzik hapı: en çok 225 px (PILL_MAX_W), taşan yazı "…" ile biter. */
  .pill.short {
    max-width: 225px;
  }
  .clip {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .who {
    max-width: 120px;
    flex: none;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  /* Arka plandaki işin adı (en çok 26 harf) proje adından uzun olabilir. */
  .who.job {
    max-width: 180px;
  }
  .pill.bub {
    gap: 5px;
    padding: 0 9px;
  }
  /* Boştaki Zody: siyah alan gözlerle aynı boyda (26 px Zody'nin gözleri ~17×9 px). */
  .pill.quiet {
    height: 15px;
    width: 27px;
    padding: 0;
    justify-content: center;
    border-radius: calc(8px * var(--top-r, 0)) calc(8px * var(--top-r, 0)) 8px 8px;
  }
  /* Mikrofon/kamera noktası: hapın sağ dolgusunu da kaplar (küçük nokta kolay tutulsun). Yazı sığmazsa nokta değil yazı kısalır. */
  .pv {
    position: relative;
    z-index: 1;
    align-self: stretch;
    flex: none;
    display: grid;
    place-items: center;
    padding: 0 12px 0 5px;
    margin: 0 -12px 0 -5px;
  }
  .pv :global(*) {
    pointer-events: none;
  }
  .pvd {
    max-width: 354px;
  }
  .pvd.short {
    max-width: 249px;
  }
  .pvd > b {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  /* Boştaki hap nokta kadar genişler (lib/live.ts IDLE_PV_W). */
  .pvd.quiet {
    width: 37px;
    gap: 0;
    justify-content: flex-start;
  }
  .pvd.quiet .pv {
    padding: 0 5px 0 3px;
    margin: 0 0 0 -3px;
  }
  .eyes {
    display: grid;
    place-items: center;
    width: 26px;
    height: 26px;
    flex: none;
    margin-top: -3px;
  }
  /* Ara boy ve mini pencere adanın zeminini (cam dahil) alır; yalnız kapalı hap hep simsiyah. */
  .pill.open,
  .pill.mini {
    background: var(--island);
  }
  .pill.open {
    height: 92px;
    width: 440px;
    gap: 12px;
    padding: 4px 18px 8px 14px;
    border-radius: calc(22px * var(--top-r, 0)) calc(22px * var(--top-r, 0)) 22px 22px;
  }
  /* Mini pencere (Faz 9): boyu satır içi stilden (MINI_SIZE); içerik NotchMini. */
  .pill.mini {
    max-width: none;
    padding: 0;
    align-items: stretch;
    border-radius: calc(22px * var(--top-r, 0)) calc(22px * var(--top-r, 0)) 22px 22px;
  }
  .bub:hover {
    background: color-mix(in srgb, var(--k) 10%, var(--island));
  }
  .hit {
    position: absolute;
    inset: 0;
  }
  .pill > :not(.hit, .line, .mini-ic, .zone, .pv) {
    position: relative;
    pointer-events: none;
  }
  /* Bölünmüş hapın sol (AI) bölgesi: hapın tam boyu, solda dolguya taşar ki kenardan gelen fare de tutsun. */
  .zone {
    position: relative;
    z-index: 1;
    align-self: stretch;
    place-items: center;
    margin: 0 -4px 0 -8px;
    padding: 0 4px 0 8px;
    border-radius: calc(14px * var(--top-r, 0)) 0 0 14px;
  }
  .zone:hover {
    background: var(--wa-5);
  }
  .zone :global(*) {
    pointer-events: none;
  }

  /* Sade B Ç1: hapın altında 2 px düz çizgi, durum renginde. Durum değişince soldan bir kez dolar (scaleX),
     sonra durur; sonsuz animasyon yok (eski akan kesik çerçeve kalktı). */
  .line {
    position: absolute;
    left: 10px;
    right: 10px;
    bottom: 0;
    height: 2px;
    border-radius: 2px;
    background: var(--k);
    pointer-events: none;
    transform-origin: left;
  }
  /* Ana hapın sağındaki müzik/sayaç simgeleri: ince ayraç, 14 px simge; her biri tıklanır. */
  .vs {
    width: 1px;
    height: 11px;
    margin: 0 1px 0 3px;
    background: var(--line-strong);
    flex: none;
  }
  .mini-ic {
    position: relative;
    z-index: 1;
    display: grid;
    place-items: center;
    width: 17px;
    height: 17px;
    border-radius: 5px;
    flex: none;
  }
  .mini-ic:hover {
    background: var(--wa-8);
  }
  .mini-ic :global(*) {
    pointer-events: none;
  }

  .ic,
  .big {
    flex: none;
    display: grid;
  }
  /* Küçük hapta yazı: başlık 11,5 px, ayrıntı/süre 10,5 px (ölçeğin en küçüğü; okunur kalsın). */
  b {
    font-size: var(--fs-s);
    font-weight: 600;
    color: var(--text);
    white-space: nowrap;
  }
  .dt {
    font-size: var(--fs-xs);
    color: var(--text-2);
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .mono {
    font-family: 'Cascadia Code', Consolas, monospace;
    font-size: var(--fs-xs);
  }
  .tm {
    font-size: var(--fs-xs);
    font-weight: 600;
    font-style: normal;
    font-variant-numeric: tabular-nums;
    color: var(--text-3);
    margin-left: 3px;
  }
  .bub .tm {
    margin-left: 0;
  }
  /* Kokpit oturum noktaları: 5 px, aralarında 3 px; rozet yeşil zeminli küçük sayı. */
  .ses {
    display: inline-flex;
    align-items: center;
    gap: 3px;
    margin-left: 2px;
    flex: none;
  }
  .ses i {
    width: 5px;
    height: 5px;
    border-radius: 50%;
    background: var(--d);
  }
  .ses i.todo {
    width: 6px;
    height: 6px;
    margin-left: 3px;
    background: var(--accent);
  }
  .away {
    margin-left: 3px;
    font-size: var(--fs-xs);
    font-weight: 700;
    line-height: 1;
    padding: 2px 5px;
    border-radius: 6px;
    color: var(--st-done);
    background: color-mix(in srgb, var(--st-done) 22%, transparent);
    font-variant-numeric: tabular-nums;
    animation: pop var(--t-base, 220ms) var(--ease) both;
  }
  .plus {
    font-size: var(--fs-xs);
    font-weight: 700;
    color: var(--text-2);
    background: var(--wa-8);
    border-radius: 99px;
    padding: 0 5px;
  }
  .cover {
    display: block;
    border-radius: 6px;
    overflow: hidden;
    background: var(--cover-fallback);
  }
  .cover img {
    width: 100%;
    height: 100%;
    object-fit: cover;
    display: block;
  }
  /* Durağan ekolayzer: çalarken bile kıpırdamaz. */
  .eq {
    display: inline-flex;
    gap: 2px;
    align-items: flex-end;
    height: 9px;
    margin-left: 3px;
  }
  /* Ses çubukları (17.12.2026): çalarken oynar (Ayarlar › Ada › "Ses çubukları oynasın", Hareket Kapalı değilken),
     duraklatılınca düz bir çizgiye iner ve öyle kalır. Yalnız transform; kapalı ön çizimde (.warm) oynamaz. */
  .eq i {
    width: 2px;
    height: 9px;
    border-radius: 2px;
    background: var(--k);
    transform-origin: 50% 100%;
    transform: scaleY(0.2);
    opacity: 0.6;
    transition: transform 0.3s ease, opacity 0.3s ease;
  }
  .eq.on i {
    transform: scaleY(var(--s));
    opacity: 1;
  }
  :global(.island[data-eq='on']) .eq.on i {
    animation: notch-eq 900ms ease-in-out calc(var(--i) * -170ms) infinite alternate;
  }
  :global(.island[data-eq='on'] .warm) .eq.on i {
    animation: none;
  }
  @keyframes notch-eq {
    from {
      transform: scaleY(0.25);
    }
    to {
      transform: scaleY(1);
    }
  }
  /* Müzik ara boyunda kaynak adı: tıklayınca çalan uygulamaya / sekmeye geçer. */
  .src {
    display: inline-flex;
    align-items: center;
    gap: 3px;
    padding: 0 6px;
    border-radius: 999px;
    font: inherit;
    color: var(--text-2);
    background: var(--wa-6);
    pointer-events: auto;
    cursor: pointer;
  }
  .src:hover {
    color: var(--text-1);
    background: var(--wa-10);
  }
  .src svg {
    width: 10px;
    height: 10px;
    fill: none;
    stroke: currentColor;
    stroke-width: 2.4;
    stroke-linecap: round;
  }

  /* Ara boy */
  .txt {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .txt small {
    font-size: var(--fs-11-5);
    color: var(--text-3);
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .txt b {
    font-size: var(--fs-15);
    font-weight: 650;
    display: flex;
    gap: 7px;
    align-items: baseline;
    min-width: 0;
  }
  .txt small {
    white-space: nowrap;
  }
  /* Ara boy başlığı sınırda "…" ile biter; ayrıntı (dosya adı vb.) önce daralır. */
  .tt {
    flex: 0 1 auto;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .dt2 {
    flex: 0 2 auto;
    min-width: 0;
    font-weight: 400;
    color: var(--text-2);
    overflow: hidden;
    text-overflow: ellipsis;
  }
  /* Taşan başlık: "…" yerine sağ kenarı solar; hareket açıksa 4 yarım tur kayar, başta durur. */
  .tt:global(.long) {
    text-overflow: clip;
    mask-image: linear-gradient(90deg, #000 calc(100% - 18px), transparent);
  }
  .tt:global(.long) .run {
    display: inline-block;
  }
  @media (prefers-reduced-motion: no-preference) {
    .tt:global(.long) .run {
      animation: marquee var(--run) ease-in-out 900ms 4 alternate both;
    }
  }
  @keyframes marquee {
    0%,
    15% {
      transform: none;
    }
    85%,
    100% {
      transform: translateX(var(--shift));
    }
  }
  .steps {
    display: flex;
    gap: 5px;
    align-items: center;
    margin-top: 5px;
    font-size: var(--fs-11);
    color: var(--text-3);
  }
  .steps > i {
    width: 18px;
    height: 4px;
    border-radius: 2px;
    background: var(--wa-12);
  }
  .steps > i.done {
    background: var(--k);
    opacity: 0.55;
  }
  .steps > i.now {
    background: var(--k);
    box-shadow: 0 0 6px var(--k);
  }
  .steps > span {
    margin-left: 4px;
  }
  .btns {
    display: flex;
    gap: 6px;
    margin-top: 6px;
    pointer-events: auto;
  }
  .btn {
    font-size: var(--fs-11-5);
    padding: 3px 10px;
    border-radius: 9px;
    color: var(--text);
    background: var(--surface-2);
    box-shadow: inset 0 1px 0 var(--wa-8);
  }
  .btn:hover {
    background: var(--surface-3);
  }
  /* Mini oynatıcı: gerçek oynatıcı tuşları (önceki / oynat-duraklat / sonraki). Yalnız transform + opacity. */
  .mctl {
    align-items: center;
    gap: 8px;
  }
  .mc {
    width: 28px;
    height: 28px;
    border-radius: 50%;
    display: grid;
    place-items: center;
    color: var(--text-2);
    transition: transform 0.12s ease, opacity 0.12s ease;
  }
  .mc:hover {
    color: var(--text);
  }
  .mc:active {
    transform: scale(0.9);
  }
  .mc svg {
    width: 14px;
    height: 14px;
    fill: currentColor;
    stroke: currentColor;
    stroke-width: 1.5;
    stroke-linejoin: round;
  }
  .mc.pp {
    width: 34px;
    height: 34px;
    background: var(--primary-bg);
    color: var(--primary-ink);
  }
  .mc.pp svg {
    width: 12px;
    height: 12px;
  }
  .rt {
    align-self: stretch;
    display: flex;
    flex-direction: column;
    justify-content: space-between;
    align-items: flex-end;
    padding: 6px 0 2px;
  }
  .rt .tm {
    font-size: var(--fs-15);
  }
  .say1 {
    font-weight: 600;
    letter-spacing: -0.01em;
    white-space: nowrap;
  }
  .sep {
    font-style: normal;
    margin: 0 5px 0 1px;
    opacity: 0.5;
  }
  .chip {
    margin-top: auto;
    padding: 3px 9px;
    border-radius: 999px;
    font-size: var(--fs-11);
    font-weight: 600;
    color: var(--text);
    background: color-mix(in srgb, var(--k) 22%, transparent);
    white-space: nowrap;
  }
  .go {
    margin-top: auto;
    font-size: var(--fs-11);
    color: var(--text-3);
    white-space: nowrap;
  }
  @media (prefers-reduced-motion: no-preference) {
    .ic,
    .big {
      animation: pop var(--t-slow) var(--spring) both;
    }
    .line {
      animation: z-fill 600ms var(--ease) 80ms both;
    }
    .pill > b,
    .pill > .dt,
    .pill > .tm,
    .txt,
    .rt {
      animation: slide var(--t-base) var(--ease) 120ms both;
    }
  }
</style>
