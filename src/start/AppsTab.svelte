<script lang="ts">
  // Uygulamalar sekmesi: bütün uygulamalar alfabe sırasıyla, sütun sütun. Liste yana kayar; tekerlek sütun sütun ilerletir.
  import type { MotionLevel } from '../lib/motion';
  import { wheelStep } from '../lib/groups';
  import AppIcon from './AppIcon.svelte';
  import { needApps, openApp, sd } from './data.svelte';
  import { withLetters, type StartApp } from './model';

  let { look, motion, onmenu }: { look: 'island' | 'band'; motion: MotionLevel; onmenu: (e: MouseEvent, app: StartApp) => void } = $props();

  let box = $state<HTMLElement>();
  $effect(() => void needApps());
  const rows = $derived(sd.apps ? withLetters(sd.apps) : null);

  let acc = 0;
  let goal = 0;
  function onwheel(e: WheelEvent) {
    if (!box) return;
    e.preventDefault();
    const s = wheelStep(acc, Math.abs(e.deltaY) >= Math.abs(e.deltaX) ? e.deltaY : e.deltaX);
    acc = s.acc;
    if (!s.dir) return;
    const step = box.querySelector<HTMLElement>('.app')?.offsetWidth ?? 240;
    // Kayma sürerken gelen adım hedefe eklenir.
    if (Math.abs(goal - box.scrollLeft) > step * 3) goal = box.scrollLeft;
    goal = Math.max(0, Math.min(box.scrollWidth - box.clientWidth, (Math.round(goal / step) + s.dir) * step));
    box.scrollTo({ left: goal, behavior: motion === 'off' ? 'instant' : 'smooth' });
  }
</script>

{#if !rows}
  <div class="say"></div>
{:else if !rows.length}
  <div class="say"><p>Uygulama listesi okunamadı.</p></div>
{:else}
  <div class="s-card list {look}" bind:this={box} {onwheel} onscrollend={() => box && (goal = box.scrollLeft)}>
    {#each rows as { app, letter } (app.id)}
      <button class="app" data-nav title={app.note ? `${app.name}, ${app.note}` : app.name} onclick={() => openApp(app.id)} oncontextmenu={e => onmenu(e, app)}>
        <em>{letter}</em><AppIcon id={app.id} name={app.name} size={28} lazy /><span class="s-cut">{app.name}{#if app.note}<small>{app.note}</small>{/if}</span>
      </button>
    {/each}
  </div>
{/if}

<style>
  .list {
    --rows: 7;
    --cols: 3;
    flex: 1;
    padding: 8px;
    display: grid;
    grid-auto-flow: column;
    grid-template-rows: repeat(var(--rows), minmax(0, 1fr));
    grid-auto-columns: calc(100% / var(--cols));
    overflow: auto hidden;
  }
  .band {
    --rows: 6;
    --cols: 4;
  }
  @media (max-width: 720px) {
    .list {
      --cols: 2;
    }
  }
  .app {
    min-width: 0;
    padding: 0 12px 0 0;
    border-radius: 12px;
    display: flex;
    align-items: center;
    gap: 12px;
    text-align: left;
    font-size: 13.5px;
    color: var(--text);
  }
  .app:hover,
  .app:focus-visible {
    background: var(--surface-2);
  }
  em {
    flex: none;
    width: 24px;
    text-align: right;
    font-size: 12px;
    font-style: normal;
    font-weight: 650;
    color: var(--accent-soft);
  }
  small {
    margin-left: 7px;
    color: var(--text-3);
    font-size: 11.5px;
  }
  .say {
    flex: 1;
    display: grid;
    place-items: center;
    color: var(--text-2);
    font-size: 14px;
  }
</style>
