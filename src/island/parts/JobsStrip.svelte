<script lang="ts">
  // R2 İşlerim şeridi: Zody'ye verilen işler (bizim ad: "Zody'nin işleri"). Veriyi J1 doldurur; liste boşken
  // çağıran şeridi hiç çizmez (shell.jobs, boy JOBS_STRIP_H). Kart = ZodyRow `chip`; tıklayınca Defter (J1).
  import ZodyRow from './ZodyRow.svelte';
  import { JOBS_MAX, type JobChip } from '../../lib/glance';

  let { jobs, onjob }: { jobs: JobChip[]; onjob?: (id: string) => void } = $props();
</script>

<div class="sec">İşlerim <span>Zody'nin işleri</span></div>
<div class="jobs">
  {#each jobs.slice(0, JOBS_MAX) as j (j.id)}
    <ZodyRow chip ready={j.ready} title={j.title} sub={j.sub} dot={j.dot} hint={j.ready ? "Defter'de aç" : undefined} onclick={() => onjob?.(j.id)} />
  {/each}
</div>

<style>
  .sec {
    flex: none;
    height: 18px;
    margin-top: 4px;
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 10.5px;
    font-weight: 700;
    letter-spacing: 0.06em;
    text-transform: uppercase;
    color: var(--text-3);
  }
  .sec span {
    font-weight: 600;
    letter-spacing: 0;
    text-transform: none;
    color: var(--text-2);
  }
  .jobs {
    flex: none;
    display: flex;
    gap: 6px;
    margin-bottom: 6px;
  }
</style>
