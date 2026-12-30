<script lang="ts">
  // İlk karşılaşma ("Hello"): ilk kurulumda şeridin içinde, Windows'un ilk kurulum karşılaması gibi dillerde
  // "Hello" bir kez döner (yalnız opacity/transform, her adım tek kez), sonra "Merhaba · Başlamak için tıkla"
  // kalıcı durur ve kıpırdamaz; tıklayınca tanıtım turu açılır. Hareket azaltılmışsa tek durağan davet.
  import { untrack } from 'svelte';
  import { Mascot } from '../../mascot';
  import { OOBE_STEP_MS, OOBE_WORDS } from '../../lib/peek';

  let { reduce = false, onopen }: { reduce?: boolean; onopen: () => void } = $props();

  let at = $state(untrack(() => reduce) ? OOBE_WORDS.length - 1 : 0);
  const done = $derived(at >= OOBE_WORDS.length - 1);

  $effect(() => {
    if (reduce || done) return;
    const t = setTimeout(() => at++, OOBE_STEP_MS);
    return () => clearTimeout(t);
  });
</script>

<button class="hello" class:still={reduce} onclick={onopen} title="Tanışalım">
  <span class="eyes"><Mascot mood={done ? 'done' : 'idle'} size={28} bare eyeColor={done ? 'var(--st-done)' : 'var(--text)'} /></span>
  {#key at}
    <span class="word" class:done>{OOBE_WORDS[at]}</span>
  {/key}
  {#if done}<span class="ask">Başlamak için tıkla</span>{/if}
</button>

<style>
  .hello {
    width: 100%;
    height: 100%;
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 0 16px 0 12px;
    border-radius: 0 0 20px 20px;
  }
  .eyes {
    display: grid;
    flex: none;
  }
  .word {
    font-size: 18px;
    font-weight: 650;
    letter-spacing: -0.01em;
    color: var(--text);
    white-space: nowrap;
  }
  .ask {
    margin-left: auto;
    font-size: var(--fs-12);
    color: var(--text-2);
    white-space: nowrap;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  @media (prefers-reduced-motion: no-preference) {
    .hello:not(.still) .word {
      animation: swap 260ms var(--ease) both;
    }
    .hello:not(.still) .ask {
      animation: swap var(--t-base) var(--ease) both;
    }
  }
  @keyframes swap {
    from {
      opacity: 0;
      transform: translateY(6px);
    }
  }
</style>
