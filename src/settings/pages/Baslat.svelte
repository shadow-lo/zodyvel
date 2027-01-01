<script lang="ts">
  // Başlat menüsü: açma anahtarı ve iki görünüm. Seçilen görünüm menünün bir sonraki açılışında gelir.
  import { data } from '../../lib/store.svelte';
  import { defaultSettings, type Settings } from '../../lib/types';
  import { update } from '../state.svelte';
  import Group from '../ui/Group.svelte';
  import Looks from '../ui/Looks.svelte';
  import Row from '../ui/Row.svelte';

  const LOOKS = [{ id: 'island', name: 'Alttan ada' }, { id: 'band', name: 'Bant' }] as const;

  const prefs = (s: Settings) => s.start ?? defaultSettings.start!;
  const start = $derived(prefs(data.settings));
  const set = (patch: Partial<typeof start>) => update(s => (s.start = { ...prefs(s), ...patch }));
</script>

<Group>
  <Row id="baslat.windows-tusu-zodyveli-acsin" checked={start.enabled} onchange={enabled => set({ enabled })} />
  {#if start.enabled}
    <Row id="baslat.menunun-gorunumu" wide>
      <Looks label="Menünün görünümü" options={LOOKS} value={start.look} onpick={look => set({ look })} cols={2}>
        {#snippet pic(id)}
          {#if id === 'island'}
            <rect x="30" y="12" width="60" height="50" rx="9" fill="var(--pic-2)" />
            <rect x="36" y="19" width="48" height="7" rx="3.5" fill="var(--pic)" />
            {#each [38, 50, 62, 74] as x, i (x)}
              <rect {x} y="33" width="8" height="8" rx="2.5" fill={i ? 'var(--pic)' : 'var(--accent)'} />
              <rect {x} y="46" width="8" height="8" rx="2.5" fill="var(--pic)" />
            {/each}
          {:else}
            <!-- Resim karttan dar: bant iki yana taşar, kenarda kesilir. -->
            <rect x="-200" y="36" width="520" height="34" fill="var(--pic-2)" />
            {#each [8, 23, 38, 53, 68, 83, 98] as x, i (x)}
              <rect {x} y="47" width="10" height="10" rx="3" fill={i ? 'var(--pic)' : 'var(--accent)'} />
            {/each}
          {/if}
        {/snippet}
      </Looks>
    </Row>
  {/if}
</Group>
