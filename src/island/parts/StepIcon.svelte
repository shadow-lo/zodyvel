<script lang="ts">
  // Adımın simgesi: bitti ✓, sürüyor (çalışıyorsa dönen halka), olmadı ×; yoksa türün simgesi.
  // `boxed` (ayrıntıdaki zaman çizgisi): simge renksiz küçük bir kutuda (sade B); sürmekte olan beyaz çerçeveli.
  import type { AgentStep } from '../../lib/types';
  import Px from './Px.svelte';

  let { step, spinning = false, boxed = false }: { step: AgentStep; spinning?: boolean; boxed?: boolean } = $props();
</script>

<span class="si {step.state}" class:boxed aria-hidden="true">
  {#if step.state === 'now' && spinning}
    <span class="spinner"></span>
  {:else if step.state === 'done' && step.kind !== 'prompt'}
    <Px name="ok"><svg viewBox="0 0 24 24"><circle cx="12" cy="12" r="9" /><path d="M8 12l3 3 5-6" /></svg></Px>
  {:else if step.state === 'failed'}
    <Px name="x"><svg viewBox="0 0 24 24"><circle cx="12" cy="12" r="9" /><path d="M9 9l6 6M15 9l-6 6" /></svg></Px>
  {:else if step.kind === 'read'}
    <Px name="doc"><svg viewBox="0 0 24 24"><path d="M5 4h10l4 4v12H5z" /><path d="M9 12h6M9 16h4" /></svg></Px>
  {:else if step.kind === 'edit' || step.kind === 'write'}
    <Px name="pen"><svg viewBox="0 0 24 24"><path d="M4 20h4L19 9l-4-4L4 16z" /></svg></Px>
  {:else if step.kind === 'bash'}
    <Px name="term"><svg viewBox="0 0 24 24"><rect x="3" y="4" width="18" height="16" rx="2" /><path d="M7 9l3 3-3 3M12 15h5" /></svg></Px>
  {:else if step.kind === 'question' || step.kind === 'approval'}
    <Px name="bang"><svg viewBox="0 0 24 24"><circle cx="12" cy="12" r="9" /><path d="M12 8v5M12 16.5v.5" /></svg></Px>
  {:else if step.kind === 'prompt'}
    <Px name="say"><svg viewBox="0 0 24 24"><path d="M4 5h16v11H9l-5 4z" /></svg></Px>
  {:else}
    <Px name="point"><svg viewBox="0 0 24 24"><circle cx="12" cy="12" r="3" /></svg></Px>
  {/if}
</span>

<style>
  .si {
    width: 14px;
    height: 14px;
    flex: none;
    display: grid;
    place-items: center;
    color: var(--text-3);
  }
  .done {
    color: var(--text-2);
  }
  .failed {
    color: var(--red);
  }
  .now {
    color: var(--teal);
  }
  .boxed {
    width: 22px;
    height: 22px;
    border-radius: 7px;
    color: var(--text-2);
    background: var(--wa-5);
    box-shadow: inset 0 0 0 1px var(--line);
  }
  .boxed.done {
    color: var(--text-2);
  }
  .boxed.failed {
    color: var(--text);
  }
  .boxed.now {
    color: var(--text);
    box-shadow: inset 0 0 0 1px var(--wa-35);
  }
  .boxed .spinner {
    border-color: var(--text);
    border-right-color: transparent;
  }
  svg {
    width: 14px;
    height: 14px;
    fill: none;
    stroke: currentColor;
    stroke-width: 2;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
  .spinner {
    width: 11px;
    height: 11px;
    border-radius: 50%;
    border: 2px solid var(--text-2);
    border-right-color: transparent;
  }
  @media (prefers-reduced-motion: no-preference) {
    /* Saniyede ~10 adım: sürekli çizim yerine kademeli dönüş. */
    .spinner {
      animation: z-spin 0.9s steps(9) infinite linear;
    }
  }
</style>
