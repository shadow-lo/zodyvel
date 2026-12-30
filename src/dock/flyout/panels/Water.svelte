<script lang="ts">
  import { waterFill } from '../../../lib/home';
  import { waterWord } from '../../../lib/water';
  import { drink, wd } from '../../../widgets/data-core.svelte';
  import TileIcon from '../../TileIcon.svelte';
  import Pix from '../Pix.svelte';
  import Ic from './Ic.svelte';
  import Num from './Num.svelte';

  let { cards }: { cards: boolean } = $props();
  const left = $derived(wd.waterGoal - wd.glasses);
  const level = $derived(waterFill(wd.glasses, wd.waterGoal));
  const word = $derived(left > 0 ? waterWord(new Date(wd.now), wd.glasses, wd.waterGoal, wd.waterFrom, wd.waterTo) : '');
  let busy = false;
  /** Bardağa basınca o bardağa kadar dolar; son dolu bardağa basınca o geri alınır. Rust bir seferde bir bardak sayar. */
  async function fillTo(cup: number) {
    if (busy) return;
    busy = true;
    const goal = cup === wd.glasses ? cup - 1 : cup;
    for (let i = Math.abs(goal - wd.glasses); i > 0; i--) await drink(goal > wd.glasses ? 1 : -1);
    busy = false;
  }
</script>

{#snippet buttons()}
  <div class="rowx six">
    <button type="button" class="pill sq" disabled={wd.glasses === 0} title="Son bardağı geri al" aria-label="Son bardağı geri al" onclick={() => drink(-1)}><Ic name="minus" size={15} /></button>
    <button type="button" class="pill main wide" onclick={() => drink(1)}><Ic name="plus" size={14} />Bir bardak içtim</button>
  </div>
{/snippet}
{#snippet say()}<b>{#if left > 0}Hedefe {left} bardak kaldı{:else}Bugünün hedefi doldu{/if}</b>{#if word}<small>{word}</small>{/if}{/snippet}

{#if cards}
  <div class="card">
    <div class="rowx">
      <span class="blue"><Pix name="drop" box={30}><TileIcon id="water" size={30} /></Pix></span>
      <span class="grow">{@render say()}</span>
      <Num text={String(wd.glasses)} dot={5} tail="/{wd.waterGoal}" />
    </div>
    <div class="cups0">
      {#each { length: wd.waterGoal } as _, i (i)}<button type="button" class:f={i < wd.glasses} aria-label="{i + 1}. bardak" aria-pressed={i < wd.glasses} onclick={() => fillTo(i + 1)}></button>{/each}
    </div>
    {@render buttons()}
  </div>
{:else}
  <div class="hero tank">
    <div class="bgx wfill" style:transform="translateY({100 - level * 100}%)"></div>
    <Num text={String(wd.glasses)} dot={10} big tail="/{wd.waterGoal}" />
    <span class="grow gap8">{@render say()}</span>
  </div>
  <div class="end6">{@render buttons()}</div>
{/if}
