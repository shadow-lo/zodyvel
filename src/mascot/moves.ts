// Karakterlerin hareketleri: hangi parça, ne kadar sürede, hangi karelerle oynar (saf veri, testli).
// Oynatan Character.svelte (Web Animations). Yalnız transform/opacity ve hepsi tek seferlik; süreklilik yok.
// Karakterin kendi hareketleri ACTS'te, hâlin hareketi (onay, soru, bitti, hata, uyku) MOODS'ta.

import type { CharacterId, CharacterMood } from './characters';

/** Oynayan parçalar; Character.svelte'de `data-p`. */
export type Part =
  | 'body' | 'look' | 'eyeL' | 'eyeR' | 'badge' | 'shadow'
  | 'earL' | 'earR' | 'leaf' | 'nodeL' | 'nodeR' | 'commit' | 'letter' | 'cupL' | 'cupR' | 'page'
  | 'star1' | 'star2' | 'star3' | 'z1' | 'z2' | 'think1' | 'think2' | 'think3' | 'wind1' | 'wind2' | 'wind3' | 'note1' | 'note2';

/** [an 0…1, transform, opaklık?, sonraki kareye yumuşatma?] */
type Frame = [at: number, transform: string, opacity?: number | null, easing?: string];

export interface Clip {
  part: Part;
  ms: number;
  delay: number;
  frames: Keyframe[];
}

const OUT = 'cubic-bezier(.3,.7,.2,1)';
const SPRING = 'cubic-bezier(.3,1.5,.5,1)';
const FALL = 'cubic-bezier(.5,0,.8,.6)';

/** Hareketi kuran yardımcı: her çağrı bir parça klibi ekler. */
class Moves {
  clips: Clip[] = [];

  add(part: Part, ms: number, frames: Frame[], delay = 0) {
    this.clips.push({
      part,
      ms,
      delay,
      frames: frames.map(([offset, transform, opacity, easing]) => ({
        offset,
        transform,
        ...(opacity != null && { opacity }),
        ...(easing && { easing }),
      })),
    });
  }

  blink(delay = 0, eyes: Part[] = ['eyeL', 'eyeR']) {
    for (const eye of eyes) this.add(eye, 200, [[0, 'none'], [0.5, 'scale(1.1,.1)'], [1, 'none']], delay);
  }

  hop(height: number, delay = 0, ms = 620) {
    this.add('body', ms, [[0, 'none', null, OUT], [0.18, 'scale(1.07,.9)', null, OUT], [0.48, `translateY(${-height}px) scale(.96,1.05)`, null, FALL], [0.78, 'scale(1.08,.9)', null, OUT], [1, 'none']], delay);
    this.add('shadow', ms, [[0, 'none'], [0.48, 'scale(.72)'], [0.78, 'scale(1.06)'], [1, 'none']], delay);
  }
}

/** Baştan sona düz duran, arada verilen duruşları sırayla gezen kareler. */
const sway = (poses: string[], n: number): Frame[] =>
  Array.from({ length: n + 1 }, (_, i) => [i / n, i === 0 || i === n ? 'none' : poses[(i - 1) % poses.length]!, null, OUT]);

type Move = (m: Moves) => void;

const ACTS: Record<CharacterId, Move[]> = {
  zody: [
    // Başını yana eğip göz kırpar.
    m => {
      m.add('body', 1500, [[0, 'none', null, OUT], [0.2, 'rotate(-9deg)'], [0.55, 'rotate(-9deg)', null, OUT], [0.75, 'rotate(5deg)', null, OUT], [1, 'none']]);
      m.blink(480, ['eyeR']);
    },
    // Sağa sola bakar, zıplar.
    m => {
      m.add('look', 1500, [[0, 'none', null, OUT], [0.18, 'translateX(-6px)'], [0.45, 'translateX(-6px)', null, OUT], [0.62, 'translateX(6px)'], [0.85, 'translateX(6px)', null, OUT], [1, 'none']]);
      m.hop(12, 1500);
    },
  ],
  claude: [
    // Yukarı bakıp düşünür, düşünce balonları çıkar.
    m => {
      m.add('look', 2600, [[0, 'none', null, OUT], [0.12, 'translate(5px,-5px)'], [0.82, 'translate(5px,-5px)', null, OUT], [1, 'none']]);
      m.add('body', 2600, [[0, 'none', null, OUT], [0.15, 'rotate(-5deg)'], [0.8, 'rotate(-5deg)', null, OUT], [1, 'none']]);
      (['think1', 'think2', 'think3'] as const).forEach((p, i) =>
        m.add(p, 1700 - i * 200, [[0, 'scale(.2)', 0, SPRING], [0.2, 'none', 1], [0.8, 'none', 1, OUT], [1, 'translateY(-5px)', 0]], 350 + i * 230),
      );
      m.blink(2500);
    },
    // Kulaklarını oynatır.
    m => {
      m.add('earL', 900, sway(['rotate(-16deg)', 'rotate(6deg)'], 5));
      m.add('earR', 900, sway(['rotate(16deg)', 'rotate(-6deg)'], 5), 90);
      m.blink(250);
      m.add('body', 700, sway(['scale(1.04,.93)', 'scale(.98,1.03)'], 3), 850);
    },
  ],
  codex: [
    // Hızla atılır, arkasında rüzgâr çizgileri kalır.
    m => {
      m.add('body', 1000, [[0, 'none', null, OUT], [0.2, 'translateX(-7px) skewX(5deg)', null, OUT], [0.45, 'translateX(9px) skewX(-9deg)'], [0.7, 'translateX(9px) skewX(-7deg)', null, SPRING], [1, 'none']]);
      (['wind1', 'wind2', 'wind3'] as const).forEach((p, i) =>
        m.add(p, 480, [[0, 'translateX(14px) scaleX(.3)', 0], [0.35, 'none', 0.9], [1, 'translateX(-12px) scaleX(.6)', 0]], 280 + i * 70),
      );
    },
    // Çabuk çabuk bakınır, iki kez zıplar.
    m => {
      m.add('look', 900, sway(['translateX(-6px)', 'translateX(6px)'], 6));
      m.add('earL', 260, sway(['rotate(-20deg)'], 2), 150);
      m.add('earR', 260, sway(['rotate(20deg)'], 2), 480);
      m.hop(13, 900, 430);
      m.hop(9, 1330, 380);
    },
  ],
  github: [
    // Büyüteçli gözüyle satır satır inceler.
    m => {
      m.add('eyeR', 2700, [[0, 'none', null, SPRING], [0.13, 'scale(1.32)'], [0.85, 'scale(1.32)', null, OUT], [1, 'none']]);
      m.add('look', 2700, [[0, 'none', null, OUT], [0.18, 'translate(-9px,3px)'], [0.38, 'translate(-9px,3px)', null, OUT], [0.62, 'translate(5px,3px)'], [0.82, 'translate(5px,-2px)', null, OUT], [1, 'none']]);
      m.add('body', 2700, [[0, 'none', null, OUT], [0.2, 'rotate(-7deg)'], [0.38, 'rotate(-7deg)', null, OUT], [0.64, 'rotate(6deg)'], [0.84, 'rotate(6deg)', null, OUT], [1, 'none']]);
      m.blink(1150, ['eyeL']);
    },
    // Antenler arasında bir commit gezer, varınca sevinir.
    m => {
      m.add('commit', 900, [[0, 'translate(30px,8px) scale(.4)', 1], [0.25, 'translate(40px,10px)', 1], [0.5, 'translate(50px,16px)', 1], [0.75, 'translate(60px,10px)', 1], [1, 'translate(70px,8px)', 1]], 250);
      m.add('nodeL', 420, sway(['scale(1.45)'], 2));
      m.add('nodeR', 560, [[0, 'none', null, SPRING], [0.35, 'scale(1.75)', null, OUT], [1, 'none']], 1130);
      m.add('look', 1500, [[0, 'none', null, OUT], [0.15, 'translate(-7px,-5px)'], [0.75, 'translate(8px,-5px)', null, OUT], [1, 'none']]);
      m.hop(9, 1300, 520);
    },
  ],
  mail: [
    // Zarftan mektup fırlar, sallanıp geri düşer.
    m => {
      m.add('body', 520, [[0, 'none', null, OUT], [0.35, 'scale(1.07,.88)', null, OUT], [0.65, 'scale(.96,1.06)', null, OUT], [1, 'none']]);
      m.add('letter', 2300, [[0, 'none', null, SPRING], [0.2, 'translateY(-37px) rotate(-5deg)', null, OUT], [0.42, 'translateY(-34px) rotate(4deg)', null, OUT], [0.72, 'translateY(-35px) rotate(-2deg)', null, 'cubic-bezier(.6,0,.8,.5)'], [0.9, 'none'], [1, 'none']], 220);
      m.add('look', 2100, [[0, 'none', null, OUT], [0.12, 'translateY(-4px)'], [0.8, 'translateY(-4px)', null, OUT], [1, 'none']], 260);
      m.add('body', 300, sway(['scale(1.05,.94)'], 2), 2300);
    },
    // Telaşla titrer.
    m => {
      m.add('body', 760, sway(['translateX(-3px) rotate(-5deg)', 'translateX(3px) rotate(5deg)'], 8));
      m.add('look', 1300, sway(['translateX(-6px)', 'translateX(6px)'], 5));
      m.add('letter', 900, sway(['translateY(-14px)', 'translateY(-4px)'], 4), 200);
      m.blink(1350);
    },
  ],
  music: [
    // Sekiz vuruş sallanır, kulaklık atar, notalar uçar.
    m => {
      const beat = 500;
      for (let i = 0; i < 8; i++) {
        m.add('body', beat, [[0, 'none', null, OUT], [0.45, `rotate(${i % 2 ? 7 : -7}deg) translateY(4px) scale(1.02,.96)`, null, OUT], [1, 'none']], i * beat);
        m.add(i % 2 ? 'cupR' : 'cupL', beat * 0.7, [[0, 'none', null, SPRING], [0.35, 'scale(1.22)', null, OUT], [1, 'none']], i * beat);
      }
      for (let i = 0; i < 4; i++) {
        const d = i % 2 ? 1 : -1;
        m.add(i % 2 ? 'note2' : 'note1', 1300, [[0, 'translateY(14px) scale(.4)', 0, OUT], [0.25, `translate(${d * 4}px,2px) rotate(-8deg)`, 1], [0.7, `translate(${d * -2}px,-12px) rotate(9deg)`, 1], [1, `translate(${d * 5}px,-24px)`, 0]], i * 820 + 150);
      }
    },
  ],
  agenda: [
    // Takvim yaprağı açılır, kopup düşer.
    m => {
      m.add('page', 2100, [[0, 'scaleY(0)', 1, SPRING], [0.17, 'none', 1], [0.62, 'none', 1, 'cubic-bezier(.5,0,.9,.6)'], [0.8, 'translate(16px,14px) rotate(16deg)', 0.9], [1, 'translate(34px,46px) rotate(38deg)', 0]]);
      m.add('body', 360, sway(['scale(1.03,.95)'], 2), 60);
      m.blink(1750);
      m.hop(8, 1850, 480);
    },
    // Saatine bakıp doğrulur.
    m => {
      m.add('look', 1700, [[0, 'none', null, OUT], [0.2, 'translateY(5px) rotate(-3deg)'], [0.45, 'translateY(5px) rotate(-3deg)', null, SPRING], [0.6, 'translateY(-3px)'], [0.8, 'translateY(-3px)', null, OUT], [1, 'none']]);
      m.add('body', 1700, [[0, 'none', null, OUT], [0.2, 'rotate(4deg)'], [0.45, 'rotate(4deg)', null, OUT], [0.62, 'scale(.98,1.04)', null, OUT], [1, 'none']]);
      m.blink(1150);
    },
  ],
  other: [
    // Filizi büzülüp açılır.
    m => {
      m.add('leaf', 1500, [[0, 'none', null, OUT], [0.2, 'scale(.35)', null, SPRING], [0.5, 'scale(1.4)', null, OUT], [0.68, 'rotate(-12deg)', null, OUT], [0.84, 'rotate(9deg)', null, OUT], [1, 'none']]);
      m.add('body', 1100, [[0, 'none', null, OUT], [0.25, 'scale(1.07,.88)', null, OUT], [0.6, 'scale(.93,1.1)', null, OUT], [1, 'none']]);
    },
    // Merakla etrafa bakar.
    m => {
      m.add('look', 1800, [[0, 'none', null, OUT], [0.2, 'translate(-6px,-3px)'], [0.42, 'translate(-6px,-3px)', null, OUT], [0.6, 'translate(6px,3px)'], [0.82, 'translate(6px,3px)', null, OUT], [1, 'none']]);
      for (const eye of ['eyeL', 'eyeR'] as const) m.add(eye, 1800, [[0, 'none', null, SPRING], [0.2, 'scale(1.2)'], [0.82, 'scale(1.2)', null, OUT], [1, 'none']]);
      m.add('leaf', 1800, sway(['rotate(12deg)', 'rotate(-10deg)'], 5));
    },
  ],
};

const MOODS: Partial<Record<CharacterMood, Move>> = {
  attention: m => {
    m.hop(13, 0, 520);
    m.hop(8, 520, 440);
    m.add('badge', 700, [[0, 'none', null, SPRING], [0.35, 'scale(1.4)', null, OUT], [1, 'none']], 100);
  },
  question: m => {
    m.add('body', 1600, [[0, 'none', null, OUT], [0.2, 'rotate(10deg)'], [0.78, 'rotate(10deg)', null, OUT], [1, 'none']]);
    m.add('badge', 600, [[0, 'none', null, SPRING], [0.4, 'scale(1.35)', null, OUT], [1, 'none']], 250);
  },
  done: m => {
    m.hop(24, 0, 820);
    (['star1', 'star2', 'star3'] as const).forEach((p, i) =>
      m.add(p, 900, [[0, 'scale(0)', 0, SPRING], [0.35, 'scale(1.15) rotate(20deg)', 1], [1, 'scale(.3) rotate(70deg)', 0]], 390 + i * 90),
    );
  },
  error: m => m.add('body', 620, sway(['translateX(-5px) rotate(-3deg)', 'translateX(5px) rotate(3deg)'], 7)),
  sleep: m => {
    m.add('body', 3200, [[0, 'none', null, 'ease-in-out'], [0.5, 'scale(1.02,1.04)', null, 'ease-in-out'], [1, 'none']]);
    (['z1', 'z2'] as const).forEach((p, i) => m.add(p, 1900, [[0, 'translateY(8px)', 0], [0.3, 'none', 0.9], [1, 'translate(6px,-14px)', 0]], 500 + i * 600));
  },
};

const build = (move: Move): Clip[] => {
  const m = new Moves();
  move(m);
  return m.clips;
};

/**
 * Sıradaki hareket (`turn` 0'dan artar). Hâlin hareketi önce gelir, sonra her üçte bir yinelenir;
 * aralarda karakter kendi hareketlerini sırayla yapar. Uyurken yalnız nefes alır.
 */
export function moveFor(id: CharacterId, mood: CharacterMood, turn: number): Clip[] {
  const own = ACTS[id];
  const state = MOODS[mood];
  if (state && (mood === 'sleep' || turn % 3 === 0)) return build(state);
  return build(own[(state ? turn - 1 : turn) % own.length]!);
}

export const BLINK: Clip[] = build(m => m.blink());
/** Belirirken aşağıdan yükselir (peek, karşılama). */
export const RISE: Clip[] = build(m => {
  m.add('body', 420, [[0, 'translateY(46px) scale(.8)', 0, SPRING], [1, 'none', 1]]);
  m.blink(700);
});

/** Kliplerin tamamı kaç ms sürer. */
export const lengthOf = (clips: Clip[]): number => clips.reduce((end, c) => Math.max(end, c.ms + c.delay), 0);

/** Sahnede iki hareket arası mola; Müzik çalarken ritim kopmasın diye kısa. */
export function pauseFor(id: CharacterId, mood: CharacterMood): number {
  return id === 'music' && (mood === 'music' || mood === 'working') ? 500 : 2400;
}
