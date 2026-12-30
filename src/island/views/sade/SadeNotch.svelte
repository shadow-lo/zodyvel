<script lang="ts">
  // Sade kapalı ada: gözler ve en çok bir kısa yazı. Boşta yalnız gözler; ara boy, simge ve sayaç yok.
  import Zody from '../../../mascot/Zody.svelte';
  import PrivacyDot from '../../parts/PrivacyDot.svelte';
  import type { PrivacyState } from '../../../lib/privacy';
  import { compactSay } from '../../../lib/sade';
  import { minimalView, type NotchTarget, type NotchView } from '../../../lib/live';
  import type { IslandContext } from '../../../lib/store.svelte';

  interface Props {
    ctx: IslandContext;
    view: NotchView;
    width?: number;
    onopen: (target: NotchTarget) => void;
    onhover: (target: NotchTarget | null) => void;
    /** Mikrofon ve kamera noktası; null: kullanım yok. */
    pv?: PrivacyState | null;
    onpv?: (inside: boolean) => void;
  }
  let { ctx, view, width = $bindable(0), onopen, onhover, pv = null, onpv }: Props = $props();
  const m = $derived(minimalView(view));
  const say = $derived(compactSay(ctx.approvals[0] ?? null, ctx.working) || (view.notice?.title ?? ''));
  const EYE = { idle: undefined, working: 'var(--st-working)', attention: 'var(--st-approval)', done: 'var(--st-done)', error: 'var(--st-error)' } as const;
</script>

<div class="notch">
  <button class="pill" class:text={say !== ''} class:pvd={pv} bind:clientWidth={width} aria-label={say || 'Adayı aç'} onclick={() => onopen(m.target)} onmouseenter={() => onhover('idle')} onmouseleave={() => onhover(null)}>
    <span class="eyes"><Zody mood={m.state} size={26} bare eyeColor={EYE[m.state]} /></span>
    {#if say}<span class="say">{say}</span>{/if}
    {#if pv}<span class="pv" role="presentation" onmouseenter={() => onpv?.(true)} onmouseleave={() => onpv?.(false)}><PrivacyDot tone={pv} /></span>{/if}
  </button>
</div>

<style>
  .notch {
    height: 100%;
    display: flex;
    justify-content: center;
    align-items: flex-start;
  }
  .pill {
    flex: none;
    min-width: 27px;
    max-width: 260px;
    height: 15px;
    padding: 0;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 5px;
    background: var(--island);
    border-radius: calc(8px * var(--top-r, 0)) calc(8px * var(--top-r, 0)) 8px 8px;
    box-shadow: 0 0 0 1px var(--wa-5);
  }
  .text {
    height: 27px;
    padding: 0 13px 0 8px;
    border-radius: calc(13px * var(--top-r, 0)) calc(13px * var(--top-r, 0)) 13px 13px;
  }
  .eyes {
    flex: none;
    width: 26px;
    height: 26px;
    display: grid;
    place-items: center;
  }
  .pvd {
    padding-right: 5px;
  }
  .pv {
    flex: none;
    align-self: stretch;
    padding: 0 2px;
    display: grid;
    place-items: center;
  }
  .say {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-size: 12px;
    font-weight: 600;
    color: var(--text);
  }
</style>
