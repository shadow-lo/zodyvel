<script lang="ts">
  // AI geçişi: hangi AI çalışıyor, bekliyor, limitinden ne kaldı. Halkaya tıklayınca o AI'ın son oturumu öne gelir;
  // onay bekliyorsa ya da penceresi bilinmiyorsa ada AI sekmesinde açılır.
  import { onMount } from 'svelte';
  import type { ZodyMood } from '../../lib/types';
  import Face from '../Face.svelte';
  import { openSession, openTab, watchAi, watchBase, wd } from '../data.svelte';
  import type { DrawerView } from '../drawer-layout';
  import { AI_CELL, aiRows, aiTarget, isCodex, type AiId, type AiState } from './ai';
  import { AI_FACES, type RingView } from './kinds';
  import Rail from './Rail.svelte';

  let { done }: { done: (turn: number) => void } = $props();
  const MOOD: Record<AiState, ZodyMood> = { idle: 'idle', working: 'working', waiting: 'attention' };

  let rail: Rail;
  /** Bu derlemede marka logosu var mı (Rust `logo` özelliği ve arayüzün `__LOGO__` anahtarı); yalnız o zaman seçilebilir. */
  let marked = $state(false);
  /** Beyaz logoların adresi. Yalnız logolu derlemede (vite.config.ts) ve logo seçilince iner; açık kopyada dosyaları yoktur. */
  let logos = $state.raw<Record<string, string> | null>(null);

  const input = $derived(wd.rail && { prefs: wd.rail, agents: wd.agentsOn ? wd.agents : [], accounts: wd.limits, now: wd.now });
  const rows = $derived(input ? aiRows(input) : []);
  const byId = $derived(new Map(rows.map(r => [r.ring.id, r])));
  const logo = $derived(marked && wd.rail?.aiFace === 'logo' ? logos : null);

  $effect(() => {
    if (__LOGO__ && marked && wd.rail?.aiFace === 'logo' && !logos) {
      const files = Object.entries(import.meta.glob<string>('./logo/*.svg', { query: '?url', import: 'default' }));
      void Promise.all(files.map(async ([file, load]) => [file.slice('./logo/'.length, -'.svg'.length), await load()])).then(list => (logos = Object.fromEntries(list)));
    }
  });

  onMount(() => watchBase());
  onMount(() => watchAi());

  function press(id: string): void {
    const session = input && aiTarget(id as AiId, input);
    if (session) void openSession(session);
    else openTab('ai');
  }
  export function open(view: DrawerView): void {
    marked = __LOGO__ && view.logo;
    void rail.open(view);
  }
  export const close = () => rail.close();
  export const gone = () => rail.gone();
</script>

{#snippet center(ring: RingView)}
  {@const now = byId.get(ring.id)?.state ?? 'idle'}
  {@const mark = logo?.[isCodex(ring.id) ? 'codex' : 'claude']}
  {#if mark}
    <img src={mark} width="20" height="20" alt="" draggable="false" />
    {#if now !== 'idle'}<i class={now}></i>{/if}
  {:else}
    <Face who={isCodex(ring.id) ? 'codex' : 'claude'} mood={MOOD[now]} size={28} body={byId.get(ring.id)?.tint} tint={ring.id === 'claude2' ? byId.get(ring.id)?.tint : undefined} />
  {/if}
{/snippet}

<Rail bind:this={rail} kind="ai" {rows} cell={AI_CELL} {center} faces={marked ? AI_FACES : []} face={wd.rail?.aiFace ?? 'zody'} waiting={wd.waiting} {press} {done} />

<style>
  /* Logoda durum: küçük nokta (Zody'de gözleri söyler). */
  i {
    position: absolute;
    right: 9px;
    bottom: 9px;
    width: 9px;
    height: 9px;
    border-radius: 50%;
    box-shadow: 0 0 0 2px #000;
    background: var(--teal);
  }
  .waiting {
    background: var(--amber);
  }
</style>
