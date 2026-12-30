// Çekirdek komutlar: Türkçe ve İngilizce dışındaki dillerin ortak ayrıştırıcısı. Dil dosyası yalnız söz kalıplarını
// verir; sıra ve niyetler burada tektir. Saf, hiçbir şey çalıştırmaz.
// Kapsam: zamanlayıcı, odak, müzik, ses düzeyi, yapılacak ekleme, saat, tarih, pil, bugün/yarın, ajanların durumu.

import type { Lang } from '../i18n';
import { cap, captured, clean, find, has, hashTag, U } from './ortak';
import type { Grammar, Intent, JobWords } from './tur';

/** Kalıplar küçük harfli metne bakar. \b/\w her alfabede çalışır; boşluksuz yazılan dillerde kullanılmaz. */
export interface Words {
  id: Lang;
  examples: string[];
  /** Baştaki ve sondaki nezaket sözleri; atılır. */
  polite: RegExp;
  /** Sözle söylenen süreler: "eine halbe Stunde" → "30 minuten". Birimin önündeki sayı sözcükleri `numbers`. */
  spans: [RegExp, string][];
  numbers: Record<string, number>;
  minute: string;
  hour: string;

  timer: RegExp;
  /** Süreyle birlikte zamanlayıcı kuran fiil ("10 Minuten zählen"). */
  set: RegExp;
  reset: RegExp;
  left: RegExp;
  focus: RegExp;

  /** Müzik, zamanlayıcı ve odakta ortak fiiller. */
  stop: RegExp;
  go: RegExp;
  off: RegExp;
  on: RegExp;

  music: RegExp;
  next: RegExp;
  prev: RegExp;
  /** Tek başına söylenince parça değiştiren söz (tam cümle). */
  nextOnly: RegExp;
  prevOnly: RegExp;
  playing: RegExp;

  sound: RegExp;
  /** Ses sözü geçmeden de ses düzeyi olan sözler ("lauter"). */
  louder: RegExp;
  quieter: RegExp;
  up: RegExp;
  down: RegExp;
  mute: RegExp;
  unmute: RegExp;
  /** Sayının düzey olduğunu gösteren ek ("auf 40"); yoksa "10 lauter" adım sayılır. */
  to: RegExp;

  todo: RegExp[];
  todos: RegExp;
  time: RegExp;
  date: RegExp;
  battery: RegExp;
  today: RegExp;
  tomorrow: RegExp;
  /** "AI aracı" ya da "Codex" ile birlikte: ne yapıyor, bitti mi. */
  doing: RegExp;

  /** Tam cümle kalıpları. */
  hello: RegExp;
  thanks: RegExp;
  help: RegExp;
  approve: RegExp;
  pause: RegExp;
  resume: RegExp;

  job: Pick<JobWords, 'review' | 'all' | 'run'> & { report?: RegExp; name: string; cue?: RegExp };
  computer: RegExp;
  long: RegExp;
}

const AGENT = /(?<![a-z])(claude|codex)(?![a-z])/;

export function core(w: Words): Grammar {
  // Boşluksuz yazılan diller: sayı, bitişik sözcüğün içinde de aranır.
  const solid = w.id === 'ja' || w.id === 'zh';
  const names = Object.keys(w.numbers).sort((a, b) => b.length - a.length).join('|');
  const spoken = names ? new RegExp(`${solid ? '' : '(?<![\\p{L}\\p{N}])'}(${names})(?=[\\s-]*(?:${w.minute}|${w.hour}))`, 'gu') : null;
  const minute = new RegExp(`(\\d+)[\\s-]*(?:${w.minute})`);
  const hour = new RegExp(`(\\d+(?:[.,]\\d+)?)[\\s-]*(?:${w.hour})`);

  const tidy = (raw: string) => {
    let c = clean(raw);
    if (!/^zody$/i.test(c)) c = c.replace(/^zody[\s,:]+|\s+zody$/gi, '');
    // Yalnız nezaket sözünden oluşan cümle ("谢谢") olduğu gibi kalır.
    return c.replace(U(w.polite), ' ').replace(/\s+/g, ' ').trim() || c;
  };

  function minutesIn(t: string): number | null {
    let s = t;
    for (const [re, as] of w.spans) s = s.replace(U(re), as);
    if (spoken) s = s.replace(U(spoken), n => String(w.numbers[n]));
    const h = find(s, hour);
    // Saatin yazımı dakikayla karışmasın diye önce o çıkarılır.
    const m = find(h ? s.replace(h[0], ' ') : s, minute);
    const total = (h ? Math.round(Number(h[1]!.replace(',', '.')) * 60) : 0) + (m ? Number(m[1]) : 0);
    return total > 0 ? total : null;
  }

  function parse(raw: string): Intent {
    const c = tidy(raw);
    const t = c.toLocaleLowerCase(w.id);
    if (!t) return { kind: 'unknown' };

    // Onay sözle verilmez: karttaki düğmeye yönlendirilir.
    if (has(t, w.approve)) return { kind: 'talk', topic: 'approve' };
    if (t === 'zody' || has(t, w.hello)) return { kind: 'talk', topic: 'hello' };
    if (has(t, w.thanks)) return { kind: 'talk', topic: 'thanks' };
    if (has(t, w.help)) return { kind: 'talk', topic: 'help' };

    const { tag, rest } = hashTag(c);
    const text = captured(rest, [/^to-?do\s*:\s*(?<text>.+)$/i, ...w.todo]);
    if (text) return { kind: 'todo', text: cap(text, w.id), ...(tag && { tag }) };

    if (has(t, AGENT) && has(t, w.doing)) return { kind: 'ask', topic: 'agents' };
    if (has(t, w.left)) return { kind: 'ask', topic: 'timer' };
    if (has(t, w.time)) return { kind: 'ask', topic: 'time' };
    if (has(t, w.date)) return { kind: 'ask', topic: 'date' };
    if (has(t, w.battery)) return { kind: 'ask', topic: 'battery' };
    if (has(t, w.playing)) return { kind: 'ask', topic: 'music' };
    if (has(t, w.todos)) return { kind: 'ask', topic: 'todos' };
    if (has(t, w.tomorrow)) return { kind: 'ask', topic: 'tomorrow' };
    if (has(t, w.today)) return { kind: 'ask', topic: 'today' };

    const stop = has(t, w.stop) || has(t, w.off);
    if (has(t, w.focus)) return { kind: 'focus', on: !(stop || has(t, w.reset)) };

    const timer = has(t, w.timer);
    const minutes = minutesIn(t);
    if (timer || (minutes && has(t, w.set))) {
      if (has(t, w.reset) || has(t, w.off)) return { kind: 'timerOp', op: 'reset' };
      if (has(t, w.stop)) return { kind: 'timerOp', op: 'pause' };
      if (minutes) return { kind: 'timer', minutes };
      if (has(t, w.go)) return { kind: 'timerOp', op: 'start' };
      return { kind: 'ask', topic: 'timer' };
    }

    // Uzun cümle komut değildir ("sabah koşusu için bir şarkı sözü yaz"): sıradaki beyne kalır.
    if (t.split(' ').length > 8 || (solid && t.length > 24)) return { kind: 'unknown' };

    // Ses düzeyi müzikten önce: "Musik lauter" düzeydir.
    const sound = has(t, w.sound);
    if (has(t, w.unmute)) return { kind: 'volume', op: 'unmute' };
    if (has(t, w.mute)) return { kind: 'volume', op: 'mute' };
    const up = has(t, w.louder) || (sound && has(t, w.up));
    const down = has(t, w.quieter) || (sound && has(t, w.down));
    const level = Number(t.match(/(?<!\d)\d{1,3}(?!\d)/)?.[0] ?? NaN);
    if (sound && level <= 100 && (has(t, w.to) || !(up || down))) return { kind: 'volume', op: 'set', level };
    if (down) return { kind: 'volume', op: 'down' };
    if (up) return { kind: 'volume', op: 'up' };
    if (sound && stop) return { kind: 'volume', op: 'mute' };
    if (sound && has(t, w.on)) return { kind: 'volume', op: 'unmute' };

    const music = has(t, w.music);
    if (has(t, w.nextOnly) || (music && has(t, w.next))) return { kind: 'music', op: 'next' };
    if (has(t, w.prevOnly) || (music && has(t, w.prev))) return { kind: 'music', op: 'prev' };
    if (music && stop) return { kind: 'music', op: 'pause' };
    if (music && (has(t, w.go) || has(t, w.on))) return { kind: 'music', op: 'play' };

    if (has(t, w.pause)) return { kind: 'pause' };
    if (has(t, w.resume)) return { kind: 'resume' };
    return { kind: 'unknown' };
  }

  return {
    id: w.id,
    examples: w.examples,
    parse,
    job: {
      fork: /(?<![a-z])fork|форк|フォーク|포크|复刻/,
      issue: /(?<![a-z])issue|イシュー|이슈|议题/,
      // Boşluksuz dillerde "PRを": yanında Latin harfi olmaması yeter (aksanlı da: "prépare" PR değildir).
      pull: /(?<![a-zà-ÿ])prs?(?![a-zà-ÿ])|pull[ -]?request|プルリク|풀 ?리퀘스트|拉取请求|合并请求/,
      review: w.job.review,
      report: w.job.report ?? null,
      prefix: new RegExp(`^(?:zody\\s*[,:]?\\s*)?(?:job|${w.job.name})\\s*[:：]\\s*(?<text>.+)$`, 'is'),
      cue: w.job.cue ?? null,
      all: w.job.all,
      run: w.job.run,
    },
    computer: [w.computer],
    long: w.long,
  };
}
