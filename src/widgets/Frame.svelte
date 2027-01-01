<script lang="ts">
  // Bütün kartların kabuğu: zemin, konu simgesi, ad ve sağda kısa durum. `open` verilirse başlık adada açar.
  // `bare`: başlık yok, içerik kendini anlatır (ekran okuyucu adı yine söylenir).
  import type { Snippet } from 'svelte';
  import Icon from '../settings/Icon.svelte';
  import { toTab, wd, type openTab } from './data.svelte';
  import { WIDGET_ICONS } from './icons';
  import { WIDGET_NAMES, type WidgetId } from './model';

  interface Props {
    id: WidgetId;
    /** Başlıktaki ad; verilmezse widget'ın adı. */
    title?: string;
    /** Sağdaki kısa durum. Dar kartta yalnız `tight` ise görünür. */
    meta?: string;
    tight?: boolean;
    bare?: boolean;
    open?: Parameters<typeof openTab>[0];
    /** Ek sınıf (hava kartının tonu). */
    tone?: string;
    /** İçeriğin arkasında duran katman (su düzeyi). */
    back?: Snippet;
    children: Snippet;
  }
  let { id, title, meta = '', tight = false, bare = false, open, tone = '', back, children }: Props = $props();
</script>

<section class="widget {id} {tone}" class:bare aria-label={WIDGET_NAMES[id]}>
  {@render back?.()}
  {#if !bare}<h3>
    {#if open && !wd.closedTabs.has(open)}
      <button type="button" {...toTab(open)}><Icon name={WIDGET_ICONS[id]} size={16} />{title ?? WIDGET_NAMES[id]}</button>
    {:else}
      <span><Icon name={WIDGET_ICONS[id]} size={16} />{title ?? WIDGET_NAMES[id]}</span>
    {/if}
    {#if meta}<em class:wide={!tight}>{meta}</em>{/if}
  </h3>{/if}
  {@render children()}
</section>
