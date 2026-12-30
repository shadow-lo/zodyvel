<script lang="ts">
  // Yalnız sayılar: depo adları bu pencereye hiç gelmez (Rust `nameless`).
  import { wd } from '../../../widgets/data-core.svelte';
  import { githubWidget, type GithubTone } from '../../../widgets/extra';
  import { githubTile } from '../../tile-view';
  import TileIcon from '../../TileIcon.svelte';
  import Pix from '../Pix.svelte';
  import Num from './Num.svelte';

  let { cards }: { cards: boolean } = $props();
  const TONES: Record<GithubTone, string> = { bad: 'var(--red)', warn: 'var(--amber)', ok: 'var(--green)', idle: 'var(--text-3)' };
  const d = $derived(wd.nobet);
  const on = $derived(!!d?.on);
  const tile = $derived(githubTile(d));
  const rows = $derived(githubWidget(d).rows);
  const note = $derived(on ? githubWidget(d).note : tile.b);
  const counts = $derived(
    d && on && d.looked
      ? [
          { key: 'bad', n: d.ciRedCount, label: 'CI kırık' },
          { key: 'warn', n: d.reviews, label: 'İnceleme' },
          { key: 'ok', n: d.newForks + d.pushedForks + d.newIssues + d.newPulls, label: 'Yeni haber' },
        ] as const
      : [],
  );
  /** Üstteki üç sayının söylemediği satırlar. */
  const extra = $derived(cards ? rows : rows.filter(r => r.key !== 'ci' && r.key !== 'review'));
</script>

{#snippet list()}{#each extra as r (r.key)}<div class="li"><i class="dt" style:--c={TONES[r.tone]}></i><span class="tt">{r.text}</span></div>{/each}{/snippet}

{#if cards}
  <div class="card"><div class="rowx"><Pix name="branch" box={24}><TileIcon id="github" size={24} /></Pix><span class="grow"><b>{on ? 'GitHub' : tile.a}</b><small>{note}</small></span></div></div>
  {#if on && d?.looked}<div class="card tight4">{#if extra.length}{@render list()}{:else}<div class="li">Her şey sakin</div>{/if}</div>{/if}
{:else}
  <div class="rowx head0"><Pix name="branch" box={26}><TileIcon id="github" size={26} /></Pix><span class="grow"><b class="t15">{tile.a}</b><small>{note}</small></span></div>
  {#if counts.length}
    <div class="g3 end8">{#each counts as c (c.key)}<div class="cnt" class:none={!c.n} style:--c={TONES[c.key]}><Num text={String(c.n)} dot={5} /><small>{c.label}</small></div>{/each}</div>
  {/if}
  {#if extra.length}<div class="list">{@render list()}</div>{/if}
{/if}
