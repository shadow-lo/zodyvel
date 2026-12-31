<script lang="ts">
  // Sade › Zody: son cevap balonu, hazır cümleler ve yazı satırı. Cevap bekleyen kartlar burada çizilmez; o sırada ada
  // büyür ve Zody'nin tam sohbeti açılır (shell.big).
  import './sade.css';
  import { chat, putDraft, say } from '../../../lib/chat.svelte';
  import { quickSays } from '../../../lib/sade';
  import { data, startTyping, type IslandContext } from '../../../lib/store.svelte';
  import Crew from '../../../mascot/Crew.svelte';

  let { ctx }: { ctx: IslandContext } = $props();
  const last = $derived([...chat.messages].reverse().find(m => m.from === 'zody') ?? null);
  const quick = $derived(quickSays(data.settings.modules));
  let box = $state<HTMLInputElement>();
  /** Cevabın doğal boyu: iki satırı aşınca hazır cümleler yerini cevaba bırakır. */
  let tall = $state(0);
  const TWO_LINES = 38;

  async function send() {
    const text = chat.draft.trim();
    if (!text || chat.busy) return;
    chat.draft = '';
    await say(text);
  }
  function onkeydown(e: KeyboardEvent) {
    if (e.key !== 'Enter' || e.isComposing || !chat.draft.trim() || chat.busy) return;
    e.preventDefault();
    void send();
  }
  function put(text: string) {
    putDraft(text);
    box?.focus();
  }
  // Ekran yazarken kapanırsa "yazıyor" takılı kalmasın.
  $effect(() => () => void (chat.typing = false));
</script>

<div class="sd">
  <div class="talk">
    <Crew who="zody" mood={chat.busy ? 'working' : ctx.mood} size={48} />
    <div class="say" aria-live="polite" data-scroll><p bind:offsetHeight={tall}>{#if chat.busy}Düşünüyorum…{:else if last}{[last.text, ...(last.lines ?? [])].join('\n')}{:else}Ne yapalım?{/if}</p></div>
  </div>
  {#if quick.length && tall <= TWO_LINES}
    <div class="quick">
      {#each quick as q (q.name)}<button class="btn" title={q.name} onclick={() => put(q.text)}><span class="cut">{q.name}</span></button>{/each}
    </div>
  {/if}
  <div class="write">
    <input class="in" bind:this={box} bind:value={chat.draft} maxlength="500" placeholder="Zody'ye yaz…" aria-label="Zody'ye yaz" autocomplete="off" spellcheck="false" {onkeydown} onfocus={() => (startTyping(), (chat.typing = true))} onblur={() => (chat.typing = false)} />
    <button class="btn go" aria-label="Gönder" title="Gönder" disabled={!chat.draft.trim() || chat.busy} onclick={send}><svg class="pen" viewBox="0 0 24 24" aria-hidden="true"><path d="M12 19V5.5M6 11.5l6-6 6 6" /></svg></button>
  </div>
</div>

<style>
  .talk {
    flex: 1;
    min-height: 0;
    display: flex;
    align-items: center;
    gap: 12px;
  }
  .say {
    max-height: 100%;
    min-width: 0;
    box-sizing: border-box;
    padding: 9px 13px;
    border-radius: 4px 14px 14px;
    overflow-y: auto;
    scrollbar-width: thin;
    background: var(--surface);
  }
  .say p {
    margin: 0;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
    line-height: 18px;
  }
  .quick {
    flex: none;
    margin-top: 6px;
    display: flex;
    gap: 6px;
  }
  .quick .btn {
    flex: 0 1 auto;
    min-width: 0;
    height: 26px;
    border-radius: 13px;
  }
  .write {
    margin-top: 8px;
  }
  .go {
    width: 30px;
    padding: 0;
  }
</style>
