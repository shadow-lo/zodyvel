<script lang="ts">
  // Kapalı adanın çentik içeriği (DERIN 4.4): ses göstergesi, şarj anı, Uzaktan Kontrol kartı, Bitiş, minimal ya da
  // canlı çentik (ara boy / mini pencere). Kabın kendisi (.content, anahtar, geçiş) Island.svelte'dedir.
  import type { LiveItem } from '../../lib/live';
  import { data, musicControl, musicFocus } from '../../lib/store.svelte';
  import { dismissEnd, holdEnd, remoteAllowApp, remoteConfirmCard, remoteResume, remoteStop } from '../../lib/remote.svelte';
  import Notch from '../parts/Notch.svelte';
  import NotchMinimal from '../parts/NotchMinimal.svelte';
  import VolumeOsdView from '../parts/VolumeOsd.svelte';
  import ChargeMoment from '../parts/ChargeMoment.svelte';
  import NotchMini from '../parts/NotchMini.svelte';
  import Finish from '../parts/Finish.svelte';
  import WaterCard from '../parts/WaterCard.svelte';
  import RemoteNotch from '../parts/RemoteNotch.svelte';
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
{:else if n.minimal}
  <NotchMinimal view={n.view} bind:width={s.notch.width} onopen={r.openNotch} onhover={s.cursor.notchHover} />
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
    miniH={n.size?.h ?? 0}
    minipane={miniPane}
    named={s.flat}
    parked={s.notices.parked}
    dots={s.pillDots}
    away={s.pillAway}
    setup={s.setupLeft > 0}
    zdots={n.dotsSlot ? { state: n.dots.state, slot: n.dotsSlot, limits: n.dotsLimits } : null}
  />
{/if}
