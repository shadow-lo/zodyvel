// Arama yan hapı (Island kabuğunun parçası): ne zaman görünür, nerede durur, kartı ne zaman açılır. Ana hapın boyunu
// ve yerini değiştirmez; yalnız tıklanabilir alana eklenir (warm.svelte.ts). Çizimi parts/CallPill.svelte'dedir.
import { untrack } from 'svelte';
import { call, inTauri } from '../../lib/ipc';
import { callFault, liveCalls, ringingCalls } from '../../lib/calls.svelte';
import { PILL_H, callTime, cardHeight, micOf, oldest, pillWidth, place, placeRing, union, type Box, type Call } from '../../lib/calls';
import { seconds, tickSeconds } from '../../lib/seconds.svelte';
import { data } from '../../lib/store.svelte';
import { WINDOW } from '../levels';
import type { IslandShell } from './shell.svelte';

/** Fare haptan karta geçerken kapanmasın. */
const CLOSE_MS = 220;
/** "Çıktı" olayı ulaşmadıysa açık kart bu aralıkla imlecin yerini sorar (yalnız kart açıkken). */
const CHECK_MS = 1500;

/** Kartta satırın altındaki açıklama var mı: hata ya da kesin olmayan durum. */
export const hasNote = (c: Call): boolean => callFault(c.app) !== null || !c.sure || c.mic === null;

export class CallsState {
  #s: IslandShell;
  list = $derived(liveCalls());
  /** Çalan aramalar: kartı ana hapın altında durur, yan hapın kartının yerine geçer. */
  ringing = $derived(ringingCalls());
  /** Yalnız kapalı adada; karşılama, uyanış ve kış sahnelerinde çizilmez. */
  #free = $derived.by(() => this.#s.island.level === 0 && !this.#s.warm.leaving && !this.#s.tour && !this.#s.greetSize && this.#s.visible);
  on = $derived(this.list.length > 0 && this.#free);
  mic = $derived(micOf(this.list));
  since = $derived(oldest(this.list));
  time = $derived(callTime(this.since, seconds.now));
  open = $state(false);
  // Yazı her saniye değişir, kutular yalnız gerçekten değişince: alan boşuna bildirilmesin.
  #pillW = $derived(pillWidth(this.list.length, this.time));
  #cardH = $derived(this.open ? cardHeight(this.list.length, this.list.filter(hasNote).length) : null);
  /** Ana hapın genişliği: mikrofon kartı adayı büyütse de hap yerinden oynamaz. */
  #main = $derived.by(() => (this.#s.stage.on ? this.#s.stage.size.w : (this.#s.notch.base?.w ?? this.#s.size.w)));
  at = $derived.by(() => (this.on ? place(this.#main, this.#pillW, this.#cardH, WINDOW, this.#s.dock) : null));
  /** Ana hapın ya da bildirim kartının yüksekliği; yalnız kart çizilirken sorulur. */
  #over = $derived.by(() => Math.max(this.at ? PILL_H : 0, this.#s.stage.on ? this.#s.stage.size.h : (this.#s.notch.size?.h ?? this.#s.size.h)));
  ring = $derived.by<Box | null>(() => (this.ringing.length && this.#free ? placeRing(this.ringing.length, this.#over, WINDOW, this.#s.dock) : null));
  /** Tıklanabilir alana eklenen kutu. */
  area = $derived.by<Box | null>(() => (this.at || this.ring ? union([this.at?.pill ?? null, this.at?.card ?? null, this.ring]) : null));
  #timer: ReturnType<typeof setTimeout> | undefined;

  constructor(s: IslandShell) {
    this.#s = s;
    // Saniye sayacı yalnız hap ekrandayken ve süresi bilinen arama varken; bir saatlik görüşmede başka iş yok.
    $effect(() => {
      if (this.on && this.list.some(c => c.since !== null)) return tickSeconds();
    });
    $effect(() => {
      if (!this.on || this.ringing.length) untrack(() => this.#set(false));
    });
    $effect(() => {
      if (!this.open || !inTauri) return;
      const id = setInterval(() => {
        void call<boolean>('island_pointer_inside').then(inside => {
          if (inside === false) this.#set(false);
        });
      }, CHECK_MS);
      return () => clearInterval(id);
    });
  }

  #set(open: boolean) {
    clearTimeout(this.#timer);
    this.open = open;
  }

  /** Fare hapın ya da kartın üstüne geldi, çıktı. */
  hover = (inside: boolean) => {
    clearTimeout(this.#timer);
    if (inside === this.open || (inside && this.ringing.length)) return;
    this.#timer = setTimeout(() => (this.open = inside), inside ? data.settings.island.hoverDelayMs : CLOSE_MS);
  };
}
