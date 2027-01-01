<script lang="ts">
  // Halkanın düzenleyicisi: sahne, yan bölme, sürüklenen öğenin imleçteki adı ve kısa bildirim.
  import { onDestroy } from 'svelte';
  import { MAX_ITEMS } from '../../ring/geometry';
  import Chip from './Chip.svelte';
  import { RingEditor } from './draft.svelte';
  import type { Node, Source } from './model';
  import Panel from './Panel.svelte';
  import Stage from './Stage.svelte';

  const ed = new RingEditor();
  onDestroy(() => ed.destroy());

  /** Basılı tutulan öğe; imleç biraz oynayınca sürüklenir, oynamadan bırakılırsa tıklamadır. */
  const SLOP = 5;
  let held: { x: number; y: number; item: Node | Source | null; own: boolean; click?: () => void } | null = null;
  /** Sürükleme bitince gelen tıklama yutulur. */
  let eat = false;
  let at = $state.raw({ x: 0, y: 0 });

  function press(e: PointerEvent, item: Node | Source | null, own: boolean, click?: () => void) {
    if (e.button !== 0) return;
    // Dokunmatikte yan liste kaydırılır, sürüklenmez.
    held = { x: e.clientX, y: e.clientY, item: !own && e.pointerType === 'touch' ? null : item, own, click };
  }

  /** "Önerilen düzen" bütün halkayı değiştirir: ikinci basış ister. */
  const SURE_MS = 4000;
  let sure = $state(false);
  let unsure: ReturnType<typeof setTimeout> | undefined;
  onDestroy(() => clearTimeout(unsure));
  function recommend() {
    clearTimeout(unsure);
    if (sure) void ed.recommend();
    else unsure = setTimeout(() => (sure = false), SURE_MS);
    sure = !sure;
  }

  function onpointermove(e: PointerEvent) {
    if (ed.drag && !ed.file) {
      at = { x: e.clientX, y: e.clientY };
      ed.move(e.clientX, e.clientY);
    } else if (held?.item && Math.hypot(e.clientX - held.x, e.clientY - held.y) > SLOP) {
      const { item, own } = held;
      held = null;
      eat = true;
      at = { x: e.clientX, y: e.clientY };
      if (ed.begin(item, own)) ed.move(e.clientX, e.clientY);
    }
  }

  function onpointerup() {
    if (eat) setTimeout(() => (eat = false));
    if (ed.drag && !ed.file) ed.drop();
    else held?.click?.();
    held = null;
  }

  function stop() {
    held = null;
    eat = false;
    if (ed.drag && !ed.file) ed.cancel();
  }

  function onkeydown(e: KeyboardEvent) {
    if (e.key === 'Escape' && ed.drag) {
      e.preventDefault();
      ed.cancel();
    } else if (e.ctrlKey && !e.shiftKey && !e.altKey && e.key.toLowerCase() === 'z' && !(e.target instanceof HTMLInputElement && e.target.type !== 'checkbox')) {
      e.preventDefault();
      ed.undo();
    }
  }

  function onclickcapture(e: MouseEvent) {
    if (!eat) return;
    e.stopPropagation();
    e.preventDefault();
  }
</script>

<svelte:window {onpointermove} {onpointerup} onpointercancel={stop} onblur={() => (stop(), ed.hurry())} {onkeydown} {onclickcapture} />

{#if ed.ready}
  <div class="head">
    <h3>
      Halkadaki öğeler ({ed.view.length}/{MAX_ITEMS})
      <small class:done={ed.saving === 'done'} role="status">{ed.saving === 'done' ? '✓ Kaydedildi' : ed.saving === 'busy' ? 'Kaydediliyor…' : 'Değişiklikler kendiliğinden kaydedilir'}</small>
    </h3>
    <button class="link" class:sure onclick={recommend}>{sure ? 'Düzenin değişir, yine de kur' : 'Önerilen düzen'}</button>
    <button class="btn" disabled={!ed.canUndo} onclick={() => ed.undo()}>Geri al</button>
    <button class="btn primary" onclick={() => ed.save()}>Kaydet</button>
  </div>
  {#if ed.broken}<p class="warn">Liste dosyası okunamadı, bilgisayarından kurulan liste gösteriliyor. Bir şey değiştirirsen eski dosyanın kopyası saklanır.</p>{/if}
  {#if ed.failed}<p class="warn failed" role="alert">Son değişiklik kaydedilemedi: {ed.failed}</p>{/if}
  <div class="work">
    <div>
      <Stage {ed} press={(e, node, click) => press(e, node, true, click)} />
      <p class="hint">Sürükle: sırala. Kategorinin üstüne bırak: içine koy. Halkanın dışına bırak: çıkar. Bilgisayarından bir dosyayı da halkaya bırakabilirsin.</p>
    </div>
    <Panel {ed} press={(e, source) => press(e, source, false)} />
  </div>
{:else if ed.error}
  <div class="head">
    <h3>{ed.error}</h3>
    <button class="btn" onclick={() => ed.load()}>Yeniden dene</button>
  </div>
{/if}

{#if ed.drag && !ed.file}
  {@const it = ed.drag.item}
  <div class="ghost" class:out={ed.drag.own && !ed.drag.at && !ed.drag.into} style:transform="translate({at.x + 12}px, {at.y + 12}px)">
    <Chip icon={it.icon} color={it.color} image={it.drawn ? null : ed.icons[it.same]} />
    {it.name}
  </div>
{/if}
<div class="toast" class:on={ed.toast.on} role="status">{ed.toast.text}</div>

<style>
  .head {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
    padding: 13px 14px 8px 18px;
  }
  h3 {
    flex: 1 1 210px;
    margin: 0;
    font-size: var(--fs-13-5);
    font-weight: 600;
  }
  h3 small {
    display: block;
    margin-top: 2px;
    color: var(--text-3);
    font-size: var(--fs-11);
    font-weight: 400;
  }
  h3 .done {
    color: var(--green);
  }
  .failed,
  .sure {
    color: var(--red);
  }
  .warn {
    margin: 0;
    padding: 0 18px 8px;
  }
  .work {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 238px;
    border-top: 1px solid var(--line);
  }
  .hint {
    margin: 0;
    padding: 0 18px 14px;
    color: var(--text-3);
    font-size: var(--fs-12);
    line-height: 1.45;
  }
  .ghost,
  .toast {
    position: fixed;
    z-index: 50;
    pointer-events: none;
    border: 1px solid var(--line-strong);
    border-radius: 12px;
    background: var(--island);
    box-shadow: 0 12px 30px rgb(0 0 0 / 0.4);
  }
  .ghost {
    left: 0;
    top: 0;
    display: flex;
    align-items: center;
    gap: 9px;
    padding: 6px 13px 6px 7px;
    font-weight: 600;
  }
  .ghost.out {
    border-color: var(--red);
  }
  .toast {
    left: 50%;
    bottom: 22px;
    max-width: 80vw;
    padding: 9px 16px;
    opacity: 0;
    transform: translate(-50%, 14px);
    transition:
      opacity var(--t-base),
      transform var(--t-base) var(--ease);
  }
  .toast.on {
    opacity: 1;
    transform: translate(-50%, 0);
  }
</style>
