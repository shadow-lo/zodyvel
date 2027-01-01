<script lang="ts">
  // Bir modülün adadaki anahtarı. Widget'ı bundan ayrıdır; adada kapalıyken altta widget'ın bağlantısı çıkar.
  import type { Snippet } from 'svelte';
  import { isOn, setOn, type ModuleId } from '../../lib/modules';
  import { data } from '../../lib/store.svelte';
  import { update } from '../state.svelte';
  import Row from './Row.svelte';
  import WidgetOnly from './WidgetOnly.svelte';

  let { id, module, below: extra }: { id: string; module: ModuleId; below?: Snippet } = $props();
</script>

<Row {id} checked={isOn(data.settings, module)} onchange={v => update(s => setOn(s, module, v))}>
  {#snippet below()}{@render extra?.()}<WidgetOnly {module} />{/snippet}
</Row>
