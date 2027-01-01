<script lang="ts">
  // Tek ayar satırı: solda ad ve bir kısa cümle, sağda denetim. Ad, açıklama ve "?" metni rows.ts'ten gelir; duruma göre
  // değişen yazı `text`/`help` ile verilir. Üç biçim:
  //   <Row id="…" checked={…} onchange={v => …} />   aç/kapat anahtarı (satırın her yeri tıklanır)
  //   <Row id="…" to="limit" />                      başka sayfaya giden satır
  //   <Row id="…">…</Row>                            kendi denetimin (wide: denetim alt satırda, tam genişlikte)
  // `below`: adın altında uyarı, hata ya da durum yazısı.
  import type { Snippet } from 'svelte';
  import Icon from '../Icon.svelte';
  import type { Page } from '../pages';
  import { rowOf } from '../rows';
  import { go } from '../state.svelte';
  import { useMore } from './more';

  interface Props {
    id: string;
    title?: string;
    text?: string;
    help?: string;
    wide?: boolean;
    checked?: boolean;
    onchange?: (on: boolean) => void;
    disabled?: boolean;
    to?: Page;
    below?: Snippet;
    children?: Snippet;
  }
  let { id, title, text, help, wide = false, checked, onchange, disabled = false, to, below, children }: Props = $props();

  const def = $derived(rowOf(id));
  const name = $derived(title ?? def.title);
  const note = $derived(text ?? def.text);
  const more = $derived(help ?? def.help);
  let open = $state(false);
  useMore();
</script>

{#snippet words()}
  <span class="tx">
    <b>{name}{#if more}<button type="button" class="q" aria-label="Açıklama" aria-expanded={open} onclick={() => (open = !open)}>?</button>{/if}</b>
    {#if note}<small>{note}</small>{/if}
    {#if more && open}<small class="help">{more}</small>{/if}
    {@render below?.()}
  </span>
{/snippet}

{#if to}
  <button type="button" class="row golink" data-row={id} onclick={() => go(to)}>
    <span class="tx"><b>{name}</b>{#if note}<small>{note}</small>{/if}</span>
    <Icon name="chev" />
  </button>
{:else if onchange}
  <label class="row" class:disabled data-row={id}>
    {@render words()}
    <span class="ctl">
      {@render children?.()}
      <input class="switch" type="checkbox" role="switch" aria-label={name} {disabled} checked={checked ?? false} onchange={e => onchange(e.currentTarget.checked)} />
    </span>
  </label>
{:else}
  <div class="row" class:wide data-row={id}>
    {@render words()}
    {#if children}<span class="ctl">{@render children()}</span>{/if}
  </div>
{/if}
