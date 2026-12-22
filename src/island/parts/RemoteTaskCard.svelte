<script lang="ts">
  // Uzaktan Kontrol görev kartı (Faz 14b; eskiz design/uzaktan-kontrol.html ekran 1, karar K1/K4/K5).
  // Görevi yalnız bu karttaki "Başlat" açar; Zody ya da ses kendi kendine görev başlatamaz. Başlat demeden hiçbir araç
  // yüklenmez, hiçbir şey hareket etmez. Sarı = onay. Uygulama çipleri yalnız çıkarılır (ekleme yok, en az biri kalır);
  // sınırlar yalnız aşağı çekilir. 45 sn cevap yoksa kart kendiliğinden kapanır.
  import { onMount, untrack } from 'svelte';
  import Zody from '../../mascot/Zody.svelte';
  import { call, callOrThrow } from '../../lib/ipc';
  import { chat } from '../../lib/chat.svelte';
  import { startTyping } from '../../lib/store.svelte';
  import { canStart, CARD_TIMEOUT_S, cleanTask, clock, defaultChosen, minuteOptions, refreshChosen, stepOptions, toggleChosen, type RemoteCandidate, type RemoteInfo, type RemoteState } from '../../lib/remote';

  interface Props {
    info: RemoteInfo;
    onclose: () => void;
    onstarted: () => void;
    /** Sohbetten gelen istek: görev metni önceden doldurulur (kullanıcı düzenleyip Başlat der). */
    initial?: string;
  }
  let { info, onclose, onstarted, initial = '' }: Props = $props();

  let task = $state(untrack(() => initial));
  let candidates = $state<RemoteCandidate[]>([]);
  let chosen = $state<string[]>([]);
  let minutes = $state(untrack(() => info.maxMinutes));
  let steps = $state(untrack(() => info.maxSteps));
  let error = $state('');
  let busy = $state(false);
  let left = $state(CARD_TIMEOUT_S);
  let box = $state<HTMLTextAreaElement>();

  // Açık uygulamalar kart açıkken değişebilir (kart açıldıktan sonra Not Defteri açılırsa çip çıksın): 5 sn'de bir
  // yenilenir, ada gizliyken hiç (O6; her yenileme Rust'ta pencere taraması).
  async function loadCandidates(first: boolean) {
    const list = (await call<RemoteCandidate[]>('remote_candidates')) ?? [];
    candidates = list;
    chosen = first ? defaultChosen(list) : refreshChosen(chosen, list);
  }

  onMount(() => {
    void loadCandidates(true);
    box?.focus();
    // Cevap yoksa iptal (yalnız kart açıkken, saniyede bir).
    const id = setInterval(() => {
      left -= 1;
      if (left <= 0) onclose();
      else if (left % 5 === 0 && !busy && !document.hidden) void loadCandidates(false);
    }, 1000);
    return () => {
      clearInterval(id);
      chat.typing = false;
    };
  });

  const ready = $derived(canStart(task, chosen, info) && !busy);

  function toggle(exe: string) {
    chosen = toggleChosen(chosen, exe, candidates);
  }

  async function start() {
    if (!ready) return;
    busy = true;
    error = '';
    try {
      await callOrThrow<RemoteState>('remote_start', { text: cleanTask(task), allowed: chosen, minutes, steps });
      onstarted();
    } catch (e) {
      error = String(e);
      busy = false;
    }
  }

  function onkeydown(e: KeyboardEvent) {
    if (e.key === 'Enter' && !e.shiftKey) {
      e.preventDefault();
      void start();
    } else if (e.key === 'Escape') {
      e.preventDefault();
      e.stopPropagation();
      onclose();
    }
  }
</script>

<div class="rc" role="dialog" aria-label="Bilgisayarı kullanarak görev">
  <span class="zc"><Zody mood="attention" size={54} /><small>Uzaktan Kontrol</small></span>
  <div class="bd">
    <p class="q">Bilgisayarı kullanarak şunu yapayım mı?</p>
    <textarea
      bind:this={box}
      bind:value={task}
      maxlength="300"
      rows="2"
      placeholder='Örn. YouTube&apos;da "Interstellar main theme" videosunu aç ve tam ekran yap.'
      aria-label="Görev"
      spellcheck="false"
      {onkeydown}
      onfocus={() => (startTyping(), (chat.typing = true))}
      onblur={() => (chat.typing = false)}
    ></textarea>
    <div class="lim">
      <label>en çok
        <select bind:value={minutes} aria-label="Süre sınırı (dakika)">
          {#each minuteOptions(info) as m (m)}<option value={m}>{m} dk</option>{/each}
        </select>
      </label>
      <label>en çok
        <select bind:value={steps} aria-label="Adım sınırı">
          {#each stepOptions(info) as n (n)}<option value={n}>{n} adım</option>{/each}
        </select>
      </label>
      <span class="note">ekran görüntüsü diske yazılmaz</span>
    </div>
    <div class="apps" aria-label="İzinli uygulamalar">
      <span class="al">yalnız:</span>
      {#each candidates as c (c.exe)}
        {@const on = chosen.includes(c.exe)}
        <button class="chip" class:off={!on} title={c.title || c.exe} aria-pressed={on} onclick={() => toggle(c.exe)} aria-label="{c.exe} {on ? 'iznini çıkar' : 'izin ver'}">{c.exe}<i aria-hidden="true">{on ? '×' : '+'}</i></button>
      {:else}
        <span class="note">açık uygulama bulunamadı: önce kullanmak istediğin uygulamayı aç</span>
      {/each}
    </div>
    <p class="never">Zody'ye söylenir ve pencere başlığıyla denetlenir: şifre, ödeme, Gönder/Yayınla, silme. Sayfa içi alanlar tam denetlenemez, ekrana göz at. Fare ya da klavyeye dokunursan durur; Ctrl+Alt+Z her an durdurur.</p>
    {#if error}<p class="err">{error}</p>{/if}
    <div class="bt">
      <button class="btn" onclick={onclose}>Vazgeç<kbd>Esc</kbd></button>
      <button class="btn amber" disabled={!ready} onclick={start}>Başlat<kbd>Enter</kbd></button>
      <span class="cdn">{clock(left * 1000)} · cevap yoksa iptal</span>
    </div>
  </div>
</div>

<style>
  .rc {
    display: flex;
    gap: 12px;
    padding: 10px 12px;
    border-radius: 14px;
    background: var(--island);
    border: 1px solid var(--line-strong);
  }
  .zc {
    flex: none;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 4px;
    width: 64px;
  }
  .zc small {
    font-size: var(--fs-xs);
    color: var(--text-2);
    text-align: center;
  }
  .bd {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .q {
    margin: 0;
    font-size: var(--fs-l);
    font-weight: 650;
  }
  textarea {
    resize: none;
    font: inherit;
    font-size: var(--fs-m);
    color: var(--text);
    background: var(--island);
    border: 1px solid var(--line-strong);
    border-radius: 10px;
    padding: 6px 9px;
    outline: none;
  }
  textarea:focus {
    border-color: var(--wa-30);
  }
  .lim,
  .apps {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px;
    font-size: var(--fs-s);
    color: var(--text-2);
  }
  select {
    font: inherit;
    color: var(--text);
    background: var(--surface-2);
    border: 1px solid var(--line);
    border-radius: 8px;
    padding: 1px 4px;
  }
  .note,
  .al {
    color: var(--text-3);
  }
  .chip {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    height: 22px;
    padding: 0 8px;
    border-radius: 999px;
    font-size: var(--fs-s);
    color: var(--text);
    background: var(--surface-2);
    border: 1px solid var(--line-strong);
  }
  .chip:hover:not(:disabled) {
    background: var(--surface-3);
  }
  .chip.off {
    opacity: 0.55;
  }
  .chip:disabled {
    cursor: default;
  }
  .chip i {
    font-style: normal;
    color: var(--text-3);
  }
  .never {
    margin: 0;
    font-size: var(--fs-xs);
    color: var(--text-3);
  }
  .err {
    margin: 0;
    font-size: var(--fs-s);
    color: var(--red);
  }
  .bt {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .btn {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    height: 26px;
    padding: 0 12px;
    border-radius: 9px;
    font-size: var(--fs-m);
    color: var(--text);
    background: var(--surface-2);
  }
  .btn:hover:not(:disabled) {
    background: var(--surface-3);
  }
  .btn.amber {
    background: var(--primary-bg);
    color: var(--primary-ink);
    font-weight: 650;
  }
  .btn:disabled {
    opacity: 0.45;
    cursor: default;
  }
  kbd {
    font: inherit;
    font-size: var(--fs-xs);
    opacity: 0.65;
  }
  .cdn {
    margin-left: auto;
    font-size: var(--fs-xs);
    color: var(--text-3);
    font-variant-numeric: tabular-nums;
  }
</style>
