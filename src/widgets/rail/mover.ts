// Yayla giden gövdenin oynatıcısı: ray ve widget çekmecesi ortak kullanır. Kareleri spring.ts hesaplar, tarayıcı oynatır.
import { frames, settle, type Body, type Shape, type Spring } from './spring';

export class Mover<P extends string> {
  #moves: Animation[] = [];
  parts: [P, HTMLElement][] = [];

  constructor(public body: Body) {}

  /** Hareketin ekrandaki anı (sn): saat değil animasyonun kendisi, yarıda kesilince tam görünen yerden sürsün. */
  get elapsed(): number {
    return this.#moves[0] ? Number(this.#moves[0].currentTime ?? 0) / 1000 : 60;
  }
  stop(): void {
    for (const a of this.#moves) a.cancel();
    this.#moves = [];
  }
  /** Gövdeyi bulunduğu yerden yeni hâline götürür. `full` değilse hareket yok, doğrudan yerine geçer. */
  go(goal: Partial<Shape>, spring: Spring, full: boolean, draw: (s: Shape) => Record<P, string>): void {
    this.body.aim(goal, spring, this.elapsed, !full);
    this.stop();
    const end = draw(this.body.goal);
    for (const [k, el] of this.parts) el.style.transform = end[k];
    if (!full) return;
    const time = settle(spring);
    const { offsets, steps } = frames(this.body, time, draw);
    this.#moves = this.parts.map(([k, el]) => el.animate(steps.map((s, i) => ({ offset: offsets[i]!, transform: s[k] })), { duration: time * 1000 }));
  }
}
