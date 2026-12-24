<script lang="ts">
  // GitHub satırı (DetailGithub, T5 kart görünümü): solda durum simgesi (kırık CI, inceleme, bildirim, düzelen CI),
  // ortada PR/iş başlığı ve altında depo#numara · ne kadar önce, sağda durum çipi. Karta dokunmak tarayıcıda açar.
  // Düğmeler kırık CI'da hep, ötekilerde üstüne gelince görünür. "Yeniden çalıştır" ve "AI aracına düzelttir" önce
  // kartın içinde onay ister (eylem kaydında Confirm). Durağan.
  import { buttons, type RowButton } from '../../lib/github';
  import { ago, type SourceItem } from '../../lib/sources';
  import { sourceAction } from '../../lib/sources.svelte';
  import { fadeText } from '../../lib/fade-text';
  import type { PixelIcon } from '../../lib/pixel';
  import Px from './Px.svelte';

  interface Props {
    item: SourceItem;
    now?: number;
    /** Düğmeler görünsün mü. */
    expanded?: boolean;
    /** Dar kart: kısa düğme adları ve kısa onay sorusu. */
    compact?: boolean;
  }
  let { item, now = Date.now(), expanded = false, compact = false }: Props = $props();

  const SHORT: Record<string, string> = { open: 'Günlük', rerun: 'Yeniden', fix_with_claude: 'Claude', mark_read: 'Okundu' };
  const KIND = $derived(item.tag ?? 'fixed');
  /** Piksel temasındaki simgeler; diğerleri onay işareti. */
  const PIXEL: Record<string, PixelIcon> = { ci_failed: 'x', review: 'eye', notif: 'bell' };
  const CHIP: Record<string, string> = { ci_failed: 'CI kırık', review: 'İnceleme', notif: 'Bildirim', fixed: 'CI düzeldi' };

  let asking = $state<RowButton | null>(null);
  let busy = $state(false);
  let error = $state<string | null>(null);
  let done = $state<string | null>(null);

  const list = $derived(buttons(item).filter(b => b.action !== 'open' || item.tag === 'ci_failed'));
  const showActs = $derived(expanded && (list.length > 0 || asking !== null || done !== null || error !== null));

  async function run(b: RowButton) {
    if (b.confirm && asking !== b) {
      asking = b;
      return;
    }
    asking = null;
    busy = true;
    error = await sourceAction('github', item.id, b.action);
    busy = false;
    done = error ? null : b.action === 'rerun' ? 'Yeniden çalışıyor' : b.action === 'fix_with_claude' ? 'Claude başladı' : null;
  }
</script>

<div class="gh {KIND}" class:unread={item.unread} class:pinned={item.tag === 'ci_failed' || asking !== null}>
  <button class="main" onclick={() => void sourceAction('github', item.id, 'open')} title={`${item.title} · ${item.summary}`}>
    <span class="st" aria-hidden="true">
      <Px name={PIXEL[KIND] ?? 'ok'} size={KIND === 'notif' || KIND === 'review' ? 15 : undefined}><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
        {#if KIND === 'ci_failed'}
          <path d="m8 8 8 8M16 8l-8 8" />
        {:else if KIND === 'review'}
          <path d="M2 12s3.6-7 10-7 10 7 10 7-3.6 7-10 7S2 12 2 12z" /><circle cx="12" cy="12" r="2.6" />
        {:else if KIND === 'notif'}
          <path d="M6 9a6 6 0 0 1 12 0c0 6 2.5 8 2.5 8h-17S6 15 6 9" /><path d="M10.3 20.5a1.94 1.94 0 0 0 3.4 0" />
        {:else}
          <path d="m6 12.5 4 4 8-9" />
        {/if}
      </svg></Px>
    </span>
    <span class="tx">
      <b use:fadeText={item.summary}>{item.summary || item.title}</b>
      <small><span class="repo">{item.title}</span> · {ago(item.timeMs, now)}</small>
    </span>
    <span class="chip">{CHIP[KIND]}</span>
    {#if item.unread}<i class="dot" aria-label="okunmamış"></i>{/if}
  </button>
  {#if showActs}
    <div class="acts">
      {#if asking}
        <span class="ask">{compact ? 'Emin misin?' : asking.confirm}</span>
        <button class="act strong" onclick={() => asking && run(asking)}>Evet</button>
        <button class="act" onclick={() => (asking = null)}>Vazgeç</button>
      {:else if done}
        <span class="ok">{done} ✓</span>
      {:else}
        {#each list as b, i (b.action)}
          <button class="act" class:strong={i === 0 && item.tag === 'ci_failed'} disabled={busy} title={b.label} onclick={() => run(b)}>{compact ? SHORT[b.action] : b.label}</button>
        {/each}
      {/if}
      {#if error}<span class="err" title={error}>{error}</span>{/if}
    </div>
  {/if}
</div>

<style>
  .gh {
    --tone: var(--text-2);
    display: grid;
    min-width: 0;
    border-radius: 12px;
    background: var(--surface);
    box-shadow: inset 0 0 0 1px var(--line);
    transition: background 140ms var(--ease, ease);
  }
  .gh:hover,
  .gh:focus-within {
    background: var(--surface-2);
  }
  .ci_failed {
    --tone: var(--red);
    box-shadow: inset 0 0 0 1px color-mix(in srgb, var(--red) 28%, transparent);
  }
  .review {
    --tone: var(--amber);
  }
  .notif {
    --tone: var(--blue);
  }
  .fixed {
    --tone: var(--green);
  }
  .main {
    display: flex;
    align-items: center;
    gap: 10px;
    min-width: 0;
    padding: 9px 12px;
    text-align: left;
    color: var(--text-2);
  }
  .st {
    flex: none;
    width: 28px;
    height: 28px;
    display: grid;
    place-items: center;
    border-radius: 9px;
    color: var(--tone);
    background: color-mix(in srgb, var(--tone) 15%, transparent);
  }
  .st svg {
    width: 15px;
    height: 15px;
  }
  .tx {
    flex: 1;
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
  }
  .tx b {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    color: var(--text);
    font-size: var(--fs-12-5, 12.5px);
    font-weight: 600;
  }
  .gh:not(.unread) .tx b {
    font-weight: 500;
  }
  .tx small {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    color: var(--text-3);
    font-size: var(--fs-11);
    font-variant-numeric: tabular-nums;
  }
  .repo {
    color: var(--text-2);
  }
  .chip {
    flex: none;
    padding: 2px 8px;
    border-radius: 999px;
    color: var(--tone);
    background: color-mix(in srgb, var(--tone) 14%, transparent);
    font-size: var(--fs-10-5);
    font-weight: 700;
  }
  .dot {
    flex: none;
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--accent);
  }
  /* Düğmeler: kırık CI ve onay sırasında hep, ötekilerde üstüne gelince. */
  .acts {
    display: none;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px;
    padding: 0 12px 9px 50px;
    font-size: var(--fs-11-5);
  }
  .pinned .acts,
  .gh:hover .acts,
  .gh:focus-within .acts {
    display: flex;
  }
  .act {
    height: 24px;
    padding: 0 10px;
    border-radius: 8px;
    color: var(--text-2);
    background: var(--surface-2);
    font-weight: 600;
  }
  .act:hover:not(:disabled) {
    color: var(--text);
    background: var(--surface-3);
  }
  .act.strong {
    color: var(--on-accent);
    background: var(--accent);
  }
  .act.strong:hover:not(:disabled) {
    color: var(--on-accent);
    background: var(--accent-soft);
  }
  .act:disabled {
    opacity: 0.5;
  }
  .ask {
    color: var(--text);
    font-weight: 600;
  }
  .ok {
    color: var(--green);
    font-weight: 600;
  }
  .err {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    color: var(--red);
  }
</style>
