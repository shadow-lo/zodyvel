<script lang="ts">
  // Ada kabuğu: yalnız çizim. Durum makinesi, imleç, bildirim, ısıtma ve yönlendirme shell/ altındaki
  // parçalarda (DERIN 4.4); hepsi tek IslandShell nesnesini paylaşır.
  import { onMount } from 'svelte';
  import { fade } from 'svelte/transition';
  import { greetWord } from '../lib/peek';
  import { barFor, sizeFor } from './levels';
  import ColorField from './parts/ColorField.svelte';
  import Peek from './parts/Peek.svelte';
  import Welcome from './parts/Welcome.svelte';
  import SetupList from './parts/SetupList.svelte';
  import Warm from './parts/Warm.svelte';
  import Wake from './parts/Wake.svelte';
  import Hello from './parts/Hello.svelte';
  import Winter from './parts/Winter.svelte';
  import { IslandShell } from './shell/shell.svelte';
  import type { Shot } from './shell/glass.svelte';
  import IslandStage from './shell/IslandStage.svelte';
  import IslandNotch from './shell/IslandNotch.svelte';
  import NoticeStage from './parts/NoticeStage.svelte';
  import IslandGlance from './shell/IslandGlance.svelte';
  import IslandPrivacy from './shell/IslandPrivacy.svelte';
  import CallPill from './parts/CallPill.svelte';
  import { takeDir } from './bar';
  import PixelGround from './parts/PixelGround.svelte';
  import PixelSnow from './parts/PixelSnow.svelte';
  import SadeGlow from './views/sade/SadeGlow.svelte';
  import { providePixel } from '../lib/pixel-look';
  import { paintCard } from './pixel-card';

  const s = new IslandShell();
  // Parça nesneleri hiç değişmez (yalnız içleri): kısa adlarla şablona açılır.
  const { notch, warm, cursor, greeter, stage } = s;
  onMount(() => s.mount());
  providePixel({
    get on() {
      return s.pixel;
    },
    get tone() {
      return s.pixelTone;
    },
  });

  // Piksel: bildirim kartı ve küçük pencerelerin zemini renk başına bir kez çizilir (styles/pixel.css --kg).
  let cardGround = $state<string | null>(null);
  $effect(() => (s.pixel ? paintCard(s.pixelTone, url => (cardGround = url)) : undefined));

  // Ada camı: arka plan örneğini tuvale çizer (shell/glass.svelte.ts). Bulanıklığı CSS yapar.
  function paint(canvas: HTMLCanvasElement, shot: Shot) {
    const draw = (sh: Shot) => {
      canvas.width = sh.w;
      canvas.height = sh.h;
      canvas.getContext('2d')?.putImageData(new ImageData(new Uint8ClampedArray(sh.rgba), sh.w, sh.h), 0, 0);
    };
    draw(shot);
    return { update: draw };
  }
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div
  class="island"
  class:grow={warm.grow}
  class:morphing={warm.morphing}
  class:collapse={warm.collapse}
  class:reduce-motion={s.reduce}
  class:less-motion={s.less}
  class:resting={cursor.resting}
  class:at-dock={s.dock}
  class:lit={s.field !== null}
  class:glass={s.glass.live}
  class:glass-pre={s.glass.enabled && (s.island.level > 0 || warm.leaving) && !s.glass.live}
  class:glass-notch={s.glass.notch}
  data-motion={s.motion}
  data-eq={s.eq ? 'on' : 'off'}
  data-state-c
  style:--state-c={s.field ? `var(--st-${s.field.state})` : null}
  class:bare={s.island.level === 0 && !warm.leaving && (stage.on || (notch.on && (!notch.remoteOn && (notch.osdOn || notch.chargeOn || !notch.view.notice?.finish)) && !s.greetSize))}
  data-tone={s.pixel ? s.pixelTone.id : null}
  style:--kg={cardGround}
  style:--it="{warm.inset.t}px"
  style:--ir="{warm.inset.r}px"
  style:--ib="{warm.inset.b}px"
  style:--il="{warm.inset.l}px"
  style:--r="{warm.radius}px"
  style:--edge="{warm.edge}px"
  style:--morph="{warm.morph}ms"
  onmouseenter={cursor.onmouseenter}
  onmouseleave={cursor.onmouseleave}
  onmousemove={cursor.onmousemove}
>
  {#if s.glass.live && s.glass.shot}
    <canvas class="shot" use:paint={s.glass.shot} aria-hidden="true"></canvas>
  {/if}
  <div class="fill"></div>
  {#if s.pixel && s.island.level > 0}
    <div class="ground" transition:fade={{ duration: s.reduce ? 0 : 260 }}><PixelGround tone={s.pixelTone} /></div>
    {#if s.pixelTone.effect === 'snow'}
      <PixelSnow w={s.size.w} h={s.size.h} open={s.visible && s.island.level > 0} moving={s.motion === 'full'} dock={s.dock} fadeMs={s.reduce ? 0 : 260} />
    {/if}
  {/if}
  {#if s.field}
    <div class="field-box" style:height="{s.size.h}px" transition:fade={{ duration: s.reduce ? 0 : 280 }}>
      <ColorField state={s.field.state} strength={s.field.strength} detail={s.island.level === 2} reduce={s.reduce} />
    </div>
  {/if}
  {#if s.glow}<SadeGlow glow={s.glow} dim={s.glowDim} dock={s.dock} reduce={s.reduce} />{/if}
  {#if s.tour}
    <div class="content enter" style:width="{s.size.w}px" style:height="{s.size.h}px">
      {#if greeter.tourKind === 'list'}
        <SetupList onclose={() => greeter.finishTour()} />
      {:else}
        <Welcome onclose={() => greeter.finishTour()} />
      {/if}
    </div>
  {:else if warm.shown.level > 0}
    {@const shown = warm.shown}
    {@const sz = shown.profiles ? s.stripSize : shown.search ? s.searchSize : shown.write ? s.writeSize : sizeFor(shown.level as 1 | 2, shown.tab, null, s.layout, s.miniExtra, s.homeSize)}
    {#key `${shown.level}-${shown.tab}-${shown.write ?? ''}-${shown.search ?? ''}-${shown.profiles ?? ''}`}
      <!-- Z5: üst çubuktan sekme geçişinde ekran geçiş yönünden kayarak gelir (yalnız translate/opacity). -->
      {@const dir = takeDir()}
      <!-- Boş yere tıklama kısayolu yalnız fare için; klavye ayrıntıya kartlardan gider. -->
      <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
      <div class="content enter" class:drop={warm.dropIn} class:leaving={warm.leaving} class:from-r={dir > 0} class:from-l={dir < 0} style:width="{sz.w}px" style:height="{sz.h}px" style:--bar-h="{barFor(shown.level as 1 | 2, shown.tab, s.layout)}px" out:fade={{ duration: s.reduce ? 0 : 70 }} onclick={shown.level === 1 && !shown.write && !shown.search && !shown.profiles ? s.router.onminiclick : undefined}>
        <IslandStage {s} level={shown.level} t={shown.tab} scene={shown.profiles ? 'profiles' : shown.search ? 'search' : shown.write ? 'write' : ''} />
      </div>
    {/key}
  {:else if s.oobeOn}
    <div class="content" style:width="{s.size.w}px" style:height="{s.size.h}px" out:fade={{ duration: s.reduce ? 0 : 70 }}>
      <Hello reduce={s.reduce} onopen={() => greeter.beginTour()} />
    </div>
  {:else if s.wakeOn}
    <div class="content" style:width="{s.size.w}px" style:height="{s.size.h}px" out:fade={{ duration: s.reduce ? 0 : 70 }}>
      <Wake ask={greeter.wakeAsk} reduce={s.reduce} onopen={() => greeter.beginTour()} />
    </div>
  {:else if s.winter.on}
    <div class="content" style:width="{s.size.w}px" style:height="{s.size.h}px" out:fade={{ duration: s.reduce ? 0 : 200 }}>
      <Winter state={s.winter.state} dock={s.winter.dock} moving={s.motion === 'full'} reduce={s.reduce} onyes={s.winter.yes} onno={s.winter.no} ontouch={s.winter.touch} />
    </div>
  {:else if stage.on && s.island.level === 0}
    <!-- Bildirim kartı (Morf): zemini, girişi ve çıkışı kendisi çizer; ada zemini bu sırada saydam. -->
    <div class="content" style:width="{s.size.w}px" style:height="{s.size.h}px">
      <NoticeStage {s} />
    </div>
  {:else if notch.on && s.island.level === 0}
    {#key notch.osdOn ? 'osd' : notch.chargeOn && notch.charge ? notch.charge.key : notch.remoteOn && notch.remoteV ? `remote:${notch.remoteV.kind}` : (notch.view.notice?.key ?? 'live')}
      <div class="content" class:settle={warm.justClosed} style:width="{s.size.w}px" style:height="{s.size.h}px" out:fade={{ duration: s.reduce ? 0 : 70 }}>
        <IslandNotch {s} />
      </div>
    {/key}
  {:else if s.greetSize && s.island.level === 0}
    <div class="content" class:settle={warm.justClosed} style:width="{s.size.w}px" style:height="{s.size.h}px" out:fade={{ duration: s.reduce ? 0 : 70 }}>
      {#if greeter.greeting === 'hello' && !greeter.peek}
        <Peek wave={false} hello text={greetWord(new Date(notch.liveNow).getHours())} info={greeter.info} onopen={() => greeter.click()} />
      {:else}
        <Peek wave={greeter.greeting === 'hello' || !!greeter.peek?.wave} onopen={() => greeter.click()} />
      {/if}
    </div>
  {/if}
  <IslandGlance {s} />
  <IslandPrivacy {s} />
  {#if s.island.level === 0 && warm.warm}
    {@const w = warm.warm}
    {@const ws = sizeFor(w.level, w.tab, null, s.layout, s.miniExtra, s.homeSize)}
    <div class="content warm" style:width="{ws.w}px" style:height="{ws.h}px" style:--bar-h="{barFor(w.level, w.tab, s.layout)}px" aria-hidden="true" inert>
      <Warm><IslandStage {s} level={w.level} t={w.tab} /></Warm>
    </div>
  {/if}
</div>
<CallPill {s} />

<style>
  /* Ada her zaman pencere boyutundadır (levels.ts WINDOW); görünen şekil clip-path ile kırpılır.
     Dış katman kenar çizgisinin rengindedir, .fill onu 1 px içeriden ada rengiyle örter. */
  .island {
    position: absolute;
    top: 0;
    left: 50%;
    width: 740px;
    height: 460px;
    transform: translateX(-50%);
    background: color-mix(in srgb, var(--island), rgb(255 255 255) 7%);
    /* Üst kenar ekrana yapışık: üst köşeler düz, üstte kenar çizgisi yok (.at-dock ikisini de açar). */
    --rt: 0px;
    --et: 0px;
    /* İçerik üstten iner ve üste kalkar; Dock'ta -1: alttan gelir, alta iner. */
    --way: 1;
    clip-path: inset(var(--it) var(--ir) var(--ib) var(--il) round var(--rt) var(--rt) var(--r) var(--r));
    transition: clip-path var(--morph) var(--shrink);
    contain: strict;
  }
  /* "Zody'yi Dock'ta aç": ada, pencerenin sol altına yaslı ayrı kart; dört köşesi yuvarlak. --top-r: çentik
     parçalarının üst köşeleri de (parts/) yuvarlanır. */
  .at-dock {
    --rt: var(--r);
    --et: var(--edge);
    --way: -1;
    --top-r: 1;
  }
  .fill {
    position: absolute;
    inset: 0;
    background: var(--island);
    clip-path: inset(
      calc(var(--it) + var(--et)) calc(var(--ir) + var(--edge)) calc(var(--ib) + var(--edge)) calc(var(--il) + var(--edge))
        round calc(var(--rt) - var(--et)) calc(var(--rt) - var(--et)) calc(var(--r) - var(--edge)) calc(var(--r) - var(--edge))
    );
  }
  /* Şekil değişirken tek kırpma: dolgu gizli, dış katman ada renginde (kenar çizgisi varınca geri gelir). */
  .morphing {
    background: var(--island);
  }
  .morphing .fill {
    visibility: hidden;
  }
  /* Canlı çentik: ada zemini saydam, hapları ve baloncukları Notch.svelte kendisi çizer (aralar boş). */
  .bare,
  .bare .fill {
    background: transparent;
  }
  /* Ada camı (Sekmeler teması, shell/glass.svelte.ts): adanın arkasındaki ekranın küçük örneği tuvalde, CSS ile
     bulanık; adanın kendi kırpması şekli verir, dışına hiçbir şey taşmaz. Üstünde koyu yarı saydam dolgu (yazılar
     okunur kalsın), 1 px kenar çizgisinde örnek biraz açık görünür. Şekil değişirken de dolgu açık kalır.
     Örnek gelene kadar (.glass-pre) siyah yerine camın tonuna yakın koyu düz renk. */
  .shot {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    /* Bulanıklık kenarları saydamlaştırmasın diye biraz büyütülür. */
    transform: scale(1.08);
    filter: blur(16px) saturate(1.5);
    pointer-events: none;
  }
  .glass {
    --surface: rgb(255 255 255 / 0.06);
    --surface-2: rgb(255 255 255 / 0.09);
    --surface-3: rgb(255 255 255 / 0.13);
    --line: rgb(255 255 255 / 0.1);
    background: rgb(22 23 30);
  }
  .glass .fill {
    background: rgb(10 11 16 / 0.58);
  }
  .glass.morphing .fill {
    visibility: visible;
  }
  /* Kapalı adada fareyle açılan ara boy ve mini pencere de cam (17.12.2026; küçük hap simsiyah): tuval bölgenin içinde görünür, hap
     simsiyah yerine yarı saydam koyu bir tonla örter; ada dolgusu bu sırada çizilmez. */
  .glass-notch,
  .glass-notch .fill {
    background: transparent;
  }
  .glass-notch {
    --island: rgb(10 11 16 / 0.55);
  }
  .glass-pre,
  .glass-pre .fill {
    background: rgb(22 23 30);
  }
  .grow {
    transition-timing-function: var(--spring-open);
  }
  /* Kapanış (shell/warm.svelte.ts CLOSE_MS): hızlı kalkış, yumuşak iniş; şekil çentiğe süzülerek çekilir, taşmaz.
     --leave = LEAVE_MS / LEAVE_LESS_MS (içeriğin kalkıp solma süresi). */
  .island {
    --close: cubic-bezier(0.32, 0.72, 0, 1);
    --leave: 200ms;
    --leave-ease: cubic-bezier(0.4, 0, 1, 1);
  }
  .collapse {
    transition-timing-function: var(--close);
  }
  .less-motion {
    --leave: 120ms;
  }
  .less-motion.collapse {
    transition-timing-function: var(--shrink);
  }
  .resting :global(*) {
    animation-play-state: paused !important;
  }
  /* Tek seferlik giriş animasyonları (G4 kademe, G2 şerit, G3 nabız, G5: .once) dinlenmede de biter; yoksa
     'both' dolgusuyla görünmez kalırlar. */
  .resting :global(.once),
  .resting .enter > :global(*),
  .resting .enter > :global(* > *),
  .resting .drop,
  .resting .settle {
    animation-play-state: running !important;
  }
  /* Renk alanı varken cam kartlar (AI: .card, raf: .item) koyu bir zemin alır: alan altından yine görünür
     ama yazılar okunur kalır. İç içe kart (ör. onay kartı) ikinci kez koyulaşmaz. */
  .island.lit :global(.card),
  .island.lit :global(.item) {
    background: var(--glass), var(--glass-base);
  }
  .island.lit :global(.card .card) {
    background: none;
  }
  .ground {
    position: absolute;
    inset: 0;
    pointer-events: none;
  }
  .field-box {
    position: absolute;
    z-index: 0;
    left: var(--il);
    right: var(--ir);
    bottom: var(--ib);
    pointer-events: none;
  }
  .content {
    position: absolute;
    z-index: 1;
    top: 0;
    left: 50%;
    transform: translateX(-50%);
  }
  .at-dock .content {
    top: auto;
    bottom: 0;
    left: 0;
    transform: none;
  }
  /* G4 kademeli belirme: önce simge çubuğu, sonra görünümün kartları --stagger (30 ms) arayla, opacity ve
     4 px kayma ile. translate/scale ayrı özellik: kartın kendi transform'u (ortalama vb.) bozulmaz.
     Görünümün kökü değil çocukları canlanır (iç içe iki kayma olmasın); 7. karttan sonrası birlikte gelir. */
  .enter > :global(*:only-child),
  .enter > :global(:first-child:not(:only-child)) {
    animation: rise var(--t-base) var(--ease) 40ms both;
  }
  .enter > :global(:nth-child(n + 2) > *) {
    animation: rise var(--t-base) var(--ease) both;
    animation-delay: calc(90ms + var(--stagger) * var(--i, 6));
  }
  .enter > :global(:nth-child(n + 2) > :nth-child(1)) { --i: 0; }
  .enter > :global(:nth-child(n + 2) > :nth-child(2)) { --i: 1; }
  .enter > :global(:nth-child(n + 2) > :nth-child(3)) { --i: 2; }
  .enter > :global(:nth-child(n + 2) > :nth-child(4)) { --i: 3; }
  .enter > :global(:nth-child(n + 2) > :nth-child(5)) { --i: 4; }
  .enter > :global(:nth-child(n + 2) > :nth-child(6)) { --i: 5; }
  @keyframes rise {
    from {
      opacity: 0;
      translate: var(--rise-x, 0) var(--rise-y, calc(-4px * var(--way)));
      scale: 0.985;
    }
  }
  /* Z5: sekme geçişinde görünümün kartları geçiş yönünden gelir; üst çubuk yerinde kalır (gösterge kayar). */
  .from-r {
    --rise-x: 14px;
    --rise-y: 0px;
  }
  .from-l {
    --rise-x: -14px;
    --rise-y: 0px;
  }
  .from-r > :global(:first-child:not(:only-child)),
  .from-l > :global(:first-child:not(:only-child)) {
    animation: none;
  }
  /* Açılış (18.12.2026, "üstten düşerek"): kapalıdan açılınca içerik yukarıdan düşer, şeklin yayıyla aynı
     sürede (MORPH_MS) ve aynı eğriyle yerine oturur; kartlar bunun içinde kademeyle gelir (rise). Yalnız translate/
     scale/opacity: .content'in kendi transform'u (ortalama) bozulmaz. Üst kenardan büyür (origin üst orta). */
  .content.enter {
    transform-origin: 50% 0;
    transition:
      opacity var(--leave) var(--leave-ease),
      translate var(--leave) var(--leave-ease),
      scale var(--leave) var(--leave-ease);
  }
  .at-dock .content.enter {
    transform-origin: 0 100%;
  }
  .drop {
    animation: drop 560ms var(--spring-open) both;
  }
  @keyframes drop {
    from {
      opacity: 0;
      translate: 0 calc(-26px * var(--way));
      scale: 0.94;
    }
  }
  .less-motion .drop {
    animation: drop-less var(--t-base) var(--ease) both;
  }
  @keyframes drop-less {
    from {
      opacity: 0;
      translate: 0 calc(-6px * var(--way));
    }
  }
  /* Kapanış: içerik silinmeden önce yukarı kalkıp küçülerek solar (şekil aynı anda çentiğe çekilir). Yarıda yeniden
     açılırsa geçiş geri döner. Bu sürede tıklama almaz. */
  .content.leaving {
    opacity: 0;
    translate: 0 calc(-12px * var(--way));
    scale: 0.96;
    pointer-events: none;
    animation: none;
  }
  .less-motion .content.leaving {
    translate: 0 calc(-4px * var(--way));
    scale: 1;
  }
  /* Kapanıştan hemen sonra çentik içeriği bir anda belirmez, şekil yerine otururken yumuşakça gelir. */
  .settle {
    animation: settle 220ms var(--ease) 60ms both;
  }
  @keyframes settle {
    from {
      opacity: 0;
    }
  }
  .warm {
    opacity: 0;
    pointer-events: none;
  }
</style>
