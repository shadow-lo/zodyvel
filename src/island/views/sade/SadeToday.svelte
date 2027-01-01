<script lang="ts">
  // Sade › Bugün: saat, tarih, hava ve sıradaki plan solda; üç iş ve yeni iş satırı sağda. Hava yalnız modülü
  // açıkken, ekran açılınca bir kez okunur (sıklığı Rust sınırlar).
  import './sade.css';
  import { onMount, tick } from 'svelte';
  import { nextPlan } from '../../../lib/agenda';
  import { call } from '../../../lib/ipc';
  import { planWhen } from '../../../lib/sade';
  import { data, startTyping, todayApply, type IslandContext } from '../../../lib/store.svelte';
  import type { IslandShell } from '../../shell/shell.svelte';
  import SadeEmpty from './SadeEmpty.svelte';
  import { todoListOn } from '../../../lib/types';

  let { s, ctx }: { s: IslandShell; ctx: IslandContext } = $props();
  const now = $derived(new Date(Math.max(data.minute, Date.now())));
  const time = $derived(now.toLocaleTimeString('tr-TR', { hour: '2-digit', minute: '2-digit' }));
  const day = $derived(now.toLocaleDateString('tr-TR', { weekday: 'short', day: 'numeric', month: 'long' }));
  const plan = $derived(data.settings.modules.agenda && ctx.today ? nextPlan(ctx.today.events, now) : null);
  const listOn = $derived(todoListOn(data.settings.modules));
  // Önce açık işler; yer kalırsa bitenler de durur (yanlış basılan geri alınabilsin).
  const todos = $derived([...(ctx.today?.todos ?? [])].sort((a, b) => Number(a.done) - Number(b.done)).slice(0, 3));

  let box = $state<HTMLInputElement>();
  // Ana sayfadaki "İş ekle" ile gelindi.
  onMount(() => {
    if (!s.addTodo) return;
    s.addTodo = false;
    startTyping();
    void tick().then(() => box?.focus());
  });

  let temp = $state<number | null>(null);
  onMount(() => {
    const f = data.settings.features;
    if (f.widgetWeather && f.weatherCity) void call<{ temp: number } | null>('widgets_weather').then(w => (temp = w?.temp ?? null));
  });

  let text = $state('');
  let error = $state<string | null>(null);
  async function add(e: KeyboardEvent) {
    if (e.key !== 'Enter' || e.isComposing || !text.trim()) return;
    error = await todayApply({ op: 'addTodo', text });
    if (!error) text = '';
  }
</script>

<div class="sd">
  <div class="two" class:one={!listOn}>
    <div class="clock">
      <span class="big">{time}</span>
      <span class="cut">{day}{temp === null ? '' : ` · ${Math.round(temp)}°`}</span>
      {#if plan}<span class="pane plan" title={plan.event.title} style:--c={plan.event.color || 'var(--blue)'}><i></i><span class="tx"><b class="cut">{plan.event.title}</b><span class="t cut">{planWhen(plan, now)}</span></span></span>{/if}
    </div>
    {#if listOn}
      <div class="list">
        {#each todos as t (t.id)}
          <button class="job" class:done={t.done} title={t.done ? 'Geri al' : 'Bitir'} aria-pressed={t.done} onclick={async () => (error = await todayApply({ op: 'toggleTodo', id: t.id }))}>
            <span class="box">{#if t.done}<svg viewBox="0 0 24 24" aria-hidden="true"><path d="m5.5 12.5 4.2 4.2 8.8-9.4" /></svg>{/if}</span><span class="cut">{t.text}</span>
          </button>
        {:else}
          <SadeEmpty who="agenda" title="Açık iş yok" mood="done" />
        {/each}
        <label class="job new"><span class="box" aria-hidden="true">+</span><input class="in" bind:this={box} bind:value={text} maxlength="200" placeholder={error ?? 'Yeni iş'} aria-label="Yeni iş" autocomplete="off" spellcheck="false" onfocus={startTyping} onkeydown={add} /></label>
      </div>
    {/if}
  </div>
</div>

<style>
  .two {
    display: grid;
    grid-template-columns: 162px minmax(0, 1fr);
    align-items: center;
    gap: 12px;
  }
  .one {
    grid-template-columns: 162px;
    justify-content: center;
  }
  .clock {
    min-width: 0;
    display: grid;
    gap: 4px;
    font-size: 12.5px;
    color: var(--text-2);
  }
  .big {
    font-size: 40px;
    font-weight: 650;
    line-height: 1;
    letter-spacing: -0.02em;
    font-variant-numeric: tabular-nums;
    color: var(--text);
  }
  .plan {
    height: 50px;
    margin-top: 7px;
    padding: 0 12px;
    border-radius: 13px;
    display: flex;
    align-items: center;
    gap: 10px;
  }
  .plan i {
    flex: none;
    width: 3px;
    height: 26px;
    border-radius: 2px;
    background: var(--c);
  }
  .plan .tx {
    min-width: 0;
    display: grid;
    gap: 1px;
  }
  .plan .t {
    font-size: 12px;
  }
  .list {
    min-width: 0;
  }
  .job {
    width: 100%;
    height: 32px;
    box-sizing: border-box;
    padding: 0 8px;
    border-radius: 10px;
    display: flex;
    align-items: center;
    gap: 10px;
    text-align: left;
    color: var(--text);
  }
  button.job:hover,
  .new:focus-within {
    background: var(--surface);
  }
  .done {
    color: var(--text-3);
  }
  .box {
    flex: none;
    width: 18px;
    height: 18px;
    box-sizing: border-box;
    border: 1.5px solid var(--text-3);
    border-radius: 6px;
    display: grid;
    place-items: center;
    line-height: 1;
    color: var(--text-3);
  }
  button.job:hover .box {
    border-color: var(--green);
  }
  .new .box {
    border-style: dashed;
  }
  .done .box {
    border: 0;
    background: var(--green);
  }
  .box svg {
    width: 14px;
    height: 14px;
    fill: none;
    stroke: #0d2a1b;
    stroke-width: 3;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
</style>
