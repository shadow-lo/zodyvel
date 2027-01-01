<script lang="ts">
  // Profil şeridi (Ctrl+Alt+P): profillerin küçük ekranları yan yana. Oklar ya da yeniden kısayol seçer, 1–8 doğrudan
  // geçer, Enter seçileni açar, Esc kapatır. Ada odak almadığından klavye yalnız şerit açıkken istenir.
  import { onMount, tick } from 'svelte';
  import { call } from '../../lib/ipc';
  import { startTyping } from '../../lib/store.svelte';
  import { stripCols, type Shown } from '../../profiles/model';
  import Screen from '../../profiles/Screen.svelte';
  import type { IslandShell } from '../shell/shell.svelte';

  let { s, shown }: { s: IslandShell; shown: Shown } = $props();
  const list = $derived(shown.list);
  const cols = $derived(stripCols(list.length));
  // svelte-ignore state_referenced_locally
  let sel = $state(Math.max(0, shown.list.findIndex(p => p.id === shown.active)));
  let box: HTMLElement | undefined = $state();

  const move = (by: number) => (sel = (sel + by + list.length) % list.length);
  const pick = (i: number) => list[i] && s.router.pickProfile(list[i].id);

  function create(): void {
    s.send({ type: 'outside' });
    void call('open_settings', { page: 'profil' });
  }

  function onkeydown(e: KeyboardEvent) {
    const digit = /^(?:Digit|Numpad)([1-8])$/.exec(e.code)?.[1];
    if (e.ctrlKey || e.altKey || e.metaKey) return;
    if (e.key === 'ArrowRight' || (e.key === 'Tab' && !e.shiftKey)) move(1);
    else if (e.key === 'ArrowLeft' || e.key === 'Tab') move(-1);
    else if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
      const next = sel + (e.key === 'ArrowDown' ? cols : -cols);
      if (list[next]) sel = next;
    } else if (e.key === 'Enter' || e.key === ' ') pick(sel);
    else if (e.key === 'Escape') s.back();
    else if (digit) pick(Number(digit) - 1);
    else return;
    e.preventDefault();
  }

  onMount(() => {
    startTyping();
    void tick().then(() => box?.focus());
    s.stripNext = () => move(1);
    return () => (s.stripNext = null);
  });
</script>

<div class="strip" role="listbox" tabindex="0" aria-label="Profil seç" aria-activedescendant="strip-{sel}" style:--cols={cols} bind:this={box} {onkeydown}>
  {#each list as p, i (p.id)}
    <button type="button" id="strip-{i}" role="option" tabindex="-1" aria-selected={i === sel} class:sel={i === sel} onmouseenter={() => (sel = i)} onclick={() => pick(i)}>
      <Screen look={p} />
      <span class="nm"><kbd>{i + 1}</kbd><span>{p.name}</span>{#if p.id === shown.active}<i></i>{/if}</span>
    </button>
  {/each}
  {#if list.length === 1}
    <button type="button" class="new" tabindex="-1" onclick={create}>Yeni profil</button>
  {/if}
</div>

<style>
  .strip {
    display: grid;
    grid-template-columns: repeat(var(--cols), 150px);
    justify-content: center;
    gap: 10px;
    padding: 14px 18px 15px;
    outline: 0;
  }
  button {
    min-width: 0;
    height: 115px;
    padding: 5px;
    border-radius: 12px;
    text-align: left;
  }
  .sel {
    background: var(--wa-10);
    box-shadow: inset 0 0 0 2px var(--accent);
  }
  .nm {
    display: flex;
    align-items: center;
    gap: 8px;
    margin: 6px 4px 0;
    color: var(--text);
    font-size: var(--fs-13);
    font-weight: 600;
  }
  .nm span {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  /* Açık profil */
  .nm i {
    flex: none;
    width: 6px;
    height: 6px;
    margin-left: auto;
    border-radius: 50%;
    background: var(--accent);
  }
  .new {
    border: 1px solid var(--line-strong);
    color: var(--text-2);
    font-size: var(--fs-13);
    font-weight: 600;
    text-align: center;
  }
  .new:hover {
    color: var(--text);
  }
</style>
