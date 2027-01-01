<script lang="ts">
  // Projeler sekmesi: her projenin oturum durumu ve onunla birlikte açılacak uygulamalar. Onay buradan verilmez,
  // bekleyen projede "Adada gör" adayı açar.
  import Zody from '../mascot/Zody.svelte';
  import AppIcon from './AppIcon.svelte';
  import { PROJECT_APPS, type Project } from './model';
  import StartIcon from './StartIcon.svelte';

  interface Props {
    look: 'island' | 'band';
    projects: readonly Project[];
    onopen: (name: string) => void;
    onchoose: (name: string) => void;
    /** AI sekmesi adada kapalıysa yok. */
    onisland?: () => void;
  }
  let { look, projects, onopen, onchoose, onisland }: Props = $props();
</script>

{#if projects.length}
  <div class="grid {look}">
    {#each projects as p (p.name)}
      <article class="s-card">
        <div class="head"><Zody size={46} mood={p.mood} /><span><h3 class="s-cut" title={p.name}>{p.name}</h3><small class="s-cut s-sub {p.tone}" title={p.text}>{p.text}</small></span></div>
        {#if p.detail}<div class="more s-cut" title={p.detail}>{p.detail}</div>{/if}
        {#if p.apps.length}
          <button class="set" data-nav title="Uygulamaları değiştir" aria-label="{p.name}: uygulamaları değiştir" onclick={() => onchoose(p.name)}>
            {#each p.apps as a (a.id)}<AppIcon id={a.id} name={a.name} size={26} />{/each}
            {#if p.apps.length < PROJECT_APPS}<span class="add"><StartIcon name="plus" size={14} /></span>{/if}
          </button>
        {/if}
        <div class="act">
          {#if p.look && onisland}<button class="s-btn main" data-nav onclick={onisland}>Adada gör</button>
          {:else if p.apps.length}<button class="s-btn" data-nav onclick={() => onopen(p.name)}>Hepsini aç</button>{/if}
          {#if !p.apps.length}<button class="s-btn" data-nav onclick={() => onchoose(p.name)}>Uygulama seç</button>{/if}
        </div>
      </article>
    {/each}
  </div>
{:else}
  <div class="none"><p>Açık oturum yok. Bir oturum başlayınca projesi burada görünür.</p></div>
{/if}

<style>
  .grid {
    flex: 1;
    min-width: 0;
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    grid-auto-rows: calc((100% - 10px) / 2);
    gap: 10px;
    overflow: hidden auto;
  }
  .grid.band {
    grid-template-columns: repeat(4, minmax(0, 1fr));
    grid-auto-rows: 100%;
  }
  .grid::-webkit-scrollbar {
    width: 6px;
  }
  .grid::-webkit-scrollbar-thumb {
    border-radius: 3px;
    background: var(--wa-20);
  }
  article {
    padding: 16px;
    display: flex;
    flex-direction: column;
    overflow: hidden;
  }
  .band article {
    padding: 14px;
  }
  .head {
    display: flex;
    align-items: center;
    gap: 13px;
    min-width: 0;
  }
  .head > span {
    min-width: 0;
    flex: 1;
  }
  .band .head {
    flex-direction: column;
    align-items: flex-start;
    gap: 9px;
  }
  .band .head > span {
    width: 100%;
    flex: none;
  }
  h3 {
    margin: 0;
    font-size: 15px;
    font-weight: 620;
    line-height: 1.3;
  }
  .wait {
    color: var(--st-approval);
  }
  .error {
    color: var(--st-error);
  }
  .more {
    margin-top: 10px;
    color: var(--text-2);
    font-size: 12px;
  }
  .band .more {
    display: none;
  }
  .set {
    align-self: flex-start;
    margin: auto 0 0 -6px;
    padding: 5px 6px;
    border-radius: 10px;
    display: flex;
    align-items: center;
    gap: 7px;
    color: var(--text-2);
  }
  .band .set {
    margin-left: -4px;
    padding: 5px 4px;
    gap: 4px;
  }
  .set:hover,
  .set:focus-visible {
    background: var(--surface-2);
  }
  .add {
    width: 26px;
    height: 26px;
    border-radius: 8px;
    display: grid;
    place-items: center;
    background: var(--surface);
  }
  .act {
    margin-top: auto;
    display: flex;
    gap: 7px;
  }
  .set + .act {
    margin-top: 8px;
  }
  .act .s-btn {
    flex: 1;
    min-width: 0;
  }
  .band .act {
    flex-direction: column;
  }
  .band .act .s-btn {
    flex: none;
  }
  .none {
    flex: 1;
    display: grid;
    place-items: center;
    color: var(--text-2);
    font-size: 14px;
  }
  .none p {
    margin: 0;
  }
  @media (max-width: 959px) {
    .grid.band {
      grid-template-columns: repeat(3, minmax(0, 1fr));
    }
  }
</style>
