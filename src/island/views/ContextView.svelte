<script lang="ts">
  // Bağlam (K4; design/tema-kokpit.html "Bağlam · Raf + Yaz bir arada"): Kokpit temasında Dosya rafı ve yazma
  // tek sayfada. Solda raftaki dosyalar (çentiğe sürükle-bırak bugünkü gibi; bırakınca Raf ekranı açılır),
  // sağda sık kullanılan istemler. İstem seçilince Kokpit'in yazma kutusuna düşer ve Kokpit açılır; raftaki
  // dosyalar oradan seçili ajana gider. "Uzun yaz" yazma sahnesini açar. Hareket yok.
  import { PROMPTS } from '../../lib/cockpit';
  import { setDraft } from '../../lib/cockpit.svelte';
  import { data, shelfRemove, shelfReveal, type IslandContext } from '../../lib/store.svelte';
  import type { Tab } from '../../lib/tabs';

  interface Props {
    ctx: IslandContext;
    ontab: (tab: Tab) => void;
    /** Yazma sahnesi (özellik kapalıysa yok). */
    onwrite?: () => void;
  }
  let { ctx, ontab, onwrite }: Props = $props();

  const shelfOn = $derived(data.settings.features.shelf);

  function use(text: string) {
    setDraft(text);
    ontab('cockpit');
  }
</script>

<div class="ctx">
  <section class="drop" aria-label="Raf">
    {#if !shelfOn}
      <p class="hint">Dosya rafı kapalı; Ayarlar'dan açılır.</p>
    {:else if ctx.shelf.length}
      <ul class="files">
        {#each ctx.shelf as item (item.id)}
          <li class="file">
            <span class="fi" class:dir={item.dir}></span>
            <button class="name" title={item.path} onclick={() => shelfReveal(item)}>{item.name}</button>
            {#if item.fromPhone}<small>Telefondan</small>{/if}
            <button class="x" aria-label="{item.name} raftan kaldır" onclick={() => shelfRemove(item.id)}>×</button>
          </li>
        {/each}
      </ul>
      <p class="hint">Kokpit'te Gönder raftakileri seçili ajana verir.</p>
    {:else}
      <p class="hint">Dosyayı çentiğe bırak, burada durur; Kokpit'ten ajana verilir.</p>
    {/if}
  </section>

  <section class="tpl" aria-label="İstemler">
    {#each PROMPTS as p (p.text)}
      <button class="tp" onclick={() => use(p.text)}>
        {p.text}
        <small>{p.note}</small>
      </button>
    {/each}
    {#if onwrite}
      <button class="tp more" onclick={() => onwrite()}>Uzun yaz<small>Yazma sahnesini açar</small></button>
    {/if}
  </section>
</div>

<style>
  .ctx {
    height: calc(100% - var(--bar-h, 36px));
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 10px;
    padding: 4px 14px 12px;
    min-height: 0;
  }
  .drop {
    min-height: 0;
    display: flex;
    flex-direction: column;
    gap: 6px;
    padding: 10px;
    border-radius: 14px;
    border: 1.5px dashed var(--line-strong);
    overflow: hidden;
  }
  .files {
    margin: 0;
    padding: 0;
    list-style: none;
    display: flex;
    flex-direction: column;
    gap: 6px;
    overflow-y: auto;
    min-height: 0;
  }
  .file {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 6px 8px;
    border-radius: 10px;
    background: var(--surface-2);
    font-size: var(--fs-12);
  }
  .fi {
    flex: none;
    width: 16px;
    height: 20px;
    border-radius: 4px;
    background: color-mix(in srgb, var(--accent) 35%, var(--surface-3));
  }
  .fi.dir {
    width: 20px;
    height: 16px;
  }
  .name {
    flex: 1;
    min-width: 0;
    text-align: left;
    color: var(--text);
    background: transparent;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .file small {
    color: var(--text-3);
    font-size: var(--fs-11, 11px);
  }
  .x {
    flex: none;
    width: 20px;
    height: 20px;
    border-radius: 6px;
    color: var(--text-3);
    background: transparent;
  }
  .x:hover {
    color: var(--text);
    background: var(--surface-3);
  }
  .hint {
    margin: auto 0 0;
    text-align: center;
    font-size: var(--fs-12);
    color: var(--text-3);
  }
  .tpl {
    min-height: 0;
    display: flex;
    flex-direction: column;
    gap: 6px;
    overflow-y: auto;
  }
  .tp {
    text-align: left;
    padding: 9px 12px;
    border-radius: 12px;
    background: var(--surface-2);
    font-size: var(--fs-12);
    color: var(--text);
  }
  .tp:hover {
    background: var(--surface-3);
  }
  .tp small {
    display: block;
    margin-top: 2px;
    font-size: var(--fs-11, 11px);
    color: var(--text-3);
  }
  .tp.more {
    background: transparent;
    border: 1px dashed var(--line-strong);
    color: var(--text-2);
  }
</style>
