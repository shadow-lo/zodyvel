<script lang="ts">
  // Kapalı adanın çentik içeriği (DERIN 4.4): ses göstergesi, şarj anı, Uzaktan Kontrol kartı, Bitiş, minimal ya da
  // canlı çentik (ara boy / mini pencere). Kabın kendisi (.content, anahtar, geçiş) Island.svelte'dedir.
  import type { LiveItem } from '../../lib/live';
  import { data, musicControl, musicFocus } from '../../lib/store.svelte';
  import { dismissEnd, holdEnd, remoteAllowApp, remoteConfirmCard, remoteResume, remoteStop } from '../../lib/remote.svelte';
  import Notch from '../parts/Notch.svelte';
  import { view as lazy } from '../lazy.svelte';
  import NotchMinimal from '../parts/NotchMinimal.svelte';
  import VolumeOsdView from '../parts/VolumeOsd.svelte';
  import ChargeMoment from '../parts/ChargeMoment.svelte';
  import NotchMini from '../parts/NotchMini.svelte';
  import Finish from '../parts/Finish.svelte';
  import WaterCard from '../parts/WaterCard.svelte';
  import RemoteNotch from '../parts/RemoteNotch.svelte';
  import PrivacyCard from '../parts/PrivacyCard.svelte';
  import { privacyUses } from '../../lib/privacy.svelte';
  import { PV_EDGE, PV_GAP, PV_ROOM } from './notch.svelte';
  import type { IslandShell } from './shell.svelte';

  let { s }: { s: IslandShell } = $props();
  const n = $derived(s.notch);
  const r = $derived(s.router);
</script>

{#snippet miniPane(target: LiveItem | 'notice')}
  {@const sessionId = target === 'notice' ? n.view.notice?.open?.session : target.session}
  <NotchMini
    kind={n.miniKind ?? 'ai'}
    session={sessionId ? (s.ctx.agents.find(a => a.id === sessionId) ?? null) : null}
    music={s.ctx.music}
    art={data.artUrl}
    meters={s.ctx.meters}
    item={target === 'notice' ? null : target}
    now={Math.max(n.liveNow, data.minute)}
    reduce={s.reduce}
    onaction={r.miniAction}
  />
{/snippet}

<div class="base" style:width="{n.base?.w ?? 0}px" style:height="{n.base?.h ?? 0}px" style:--pv-room={s.privacy ? `${PV_ROOM}px` : null}>
  {#if n.osdOn && n.osd}
    <VolumeOsdView osd={n.osd} />
  {:else if n.chargeOn && n.charge}
    <ChargeMoment view={n.charge} reduce={s.reduce} less={s.less} />
  {:else if n.remoteOn && n.remoteV}
    <RemoteNotch
      view={n.remoteV}
      reduce={s.reduce}
      onstop={() => void remoteStop()}
      onresume={() => void remoteResume()}
      onallow={() => void remoteAllowApp()}
      onconfirm={() => void remoteConfirmCard()}
      onclose={dismissEnd}
      onhold={holdEnd}
    />
  {:else if n.view.notice?.finish?.kind === 'water'}
    <WaterCard notice={n.view.notice} reduce={s.reduce} onaction={r.finishAction} />
  {:else if n.view.notice?.finish}
    <Finish notice={n.view.notice} reduce={s.reduce} onopen={() => r.openNotch()} onaction={r.finishAction} />
  {:else if s.compact && !n.minimal}
    {@const Small = lazy('sadeNotch')}
    {#if Small}<Small ctx={s.ctx} view={n.view} bind:width={s.notch.width} onopen={r.openNotch} onhover={s.cursor.notchHover} pv={s.privacy} onpv={s.cursor.privacyHover} />{/if}
  {:else if n.minimal}
    <NotchMinimal view={n.view} bind:width={s.notch.width} onopen={r.openNotch} onhover={s.cursor.notchHover} pv={s.privacy} onpv={s.cursor.privacyHover} />
  {:else}
    <Notch
      view={n.view}
      peekKey={n.peekKey}
      reduce={s.reduce}
      art={data.artUrl}
      bind:width={s.notch.width}
      onopen={r.openNotch}
      onhover={s.cursor.notchHover}
      ontimer={r.timerAction}
      onmusic={musicControl}
      onsource={musicFocus}
      mini={n.miniKind}
      miniH={n.base?.h ?? 0}
      minipane={miniPane}
      named={s.flat}
      parked={s.notices.parked}
      dots={s.pillDots}
      away={s.pillAway}
      setup={s.setupLeft > 0}
      zdots={n.dotsSlot ? { state: n.dots.state, slot: n.dotsSlot, limits: n.dotsLimits } : null}
      pv={s.privacy}
      onpv={s.cursor.privacyHover}
    />
  {/if}
</div>
{#if n.privacyCard}
  <!-- .once: ada dinlenirken de belirir (Island .resting). -->
  <div class="pv-at once" style:--off="{(n.base?.h ?? 0) + PV_GAP}px" style:--edge-gap="{PV_EDGE}px"><PrivacyCard uses={privacyUses()} /></div>
{/if}

<style>
  .base {
    position: absolute;
    top: 0;
    left: 50%;
    translate: -50% 0;
  }
  .pv-at {
    position: absolute;
    top: var(--off);
    left: 50%;
    translate: -50% 0;
    animation: pv-card 160ms var(--ease) both;
  }
  :global(.at-dock) .base {
    top: auto;
    bottom: 0;
    left: 0;
    translate: none;
  }
  :global(.at-dock) .pv-at {
    top: auto;
    bottom: var(--off);
    left: var(--edge-gap);
    translate: none;
  }
  @keyframes pv-card {
    from {
      opacity: 0;
      transform: translateY(calc(-4px * var(--way, 1)));
    }
  }
  :global(.reduce-motion) .pv-at {
    animation: none;
  }
  @media (prefers-reduced-motion: reduce) {
    .pv-at {
      animation: none;
    }
  }
</style>
