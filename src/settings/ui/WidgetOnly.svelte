<script lang="ts">
  // Adada kapalı modülün widget'ı: açıksa kapatma, kapalıysa yalnız widget'ta kullanma bağlantısı (lib/modules.ts
  // widgetOnly). GitHub'da çıkmaz: widget'ı nöbet ayarına bağlı.
  import { widgetOnly, type ModuleId } from '../../lib/modules';
  import { isPart, setWidget } from '../../lib/parts';
  import { data } from '../../lib/store.svelte';
  import { update } from '../state.svelte';

  let { module }: { module: ModuleId } = $props();
  const now = $derived(module === 'github' ? null : widgetOnly(data.settings, module));

  function flip(): void {
    if (!isPart(module)) return;
    const part = module;
    const on = now === 'off';
    void update(s => setWidget(s, part, on));
  }
</script>

{#if now}
  <button type="button" class="link" onclick={flip}>{now === 'off' ? "Yalnız widget'ta kullan" : "Widget'ını da kapat"}</button>
{/if}
