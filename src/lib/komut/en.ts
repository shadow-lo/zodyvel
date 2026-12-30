// İngilizce komutlar: Türkçedekilerin hepsi. Saf; cümleyi niyete çevirir, hiçbir şey çalıştırmaz.
// İki metin yan yana yürür: `c` yazıldığı gibi (iş ve etkinlik adı "Anna", "README" kalsın), `t` küçük harfli.

import { isoDate } from '../today';
import { cap, captured, clean, EVERY, find, fold, has, hashTag, pad, U, WEEKDAYS, WEEKEND } from './ortak';
import type { Grammar, Intent, JobWhen } from './tur';

const ONES: Record<string, number> = { one: 1, two: 2, three: 3, four: 4, five: 5, six: 6, seven: 7, eight: 8, nine: 9 };
const TEENS: Record<string, number> = { ten: 10, eleven: 11, twelve: 12, thirteen: 13, fourteen: 14, fifteen: 15, sixteen: 16, seventeen: 17, eighteen: 18, nineteen: 19 };
const TENS: Record<string, number> = { twenty: 20, thirty: 30, forty: 40, fifty: 50, sixty: 60, seventy: 70, eighty: 80, ninety: 90 };
const alt = (o: Record<string, number>) => Object.keys(o).join('|');
const NUMBER = `(?:(${alt(TENS)})(?:[ -](${alt(ONES)}))?|(${alt(TEENS)}|${alt(ONES)}))`;
const UNIT = '(?:minutes?|mins?|hours?|hrs?|percent|days?)';
const toNumber = (tens?: string, one?: string, small?: string) =>
  tens ? TENS[tens.toLowerCase()]! + (one ? ONES[one.toLowerCase()]! : 0) : (TEENS[small!.toLowerCase()] ?? ONES[small!.toLowerCase()]!);
const BEFORE_UNIT = new RegExp(`\\b${NUMBER}(?=[ -]?(?:${UNIT}|am|pm|o'clock)\\b)`, 'gi');
const AFTER_AT = new RegExp(`\\b(at|past|to|by) ${NUMBER}(?= (?:today|tomorrow|tonight|on|in|for)\\b|$)`, 'gi');

/** Söz kalıpları ve sayılar. Sayı sözcüğü yalnız birimin önünde ya da saat yerinde rakam olur: "two clients" kalır. */
export function normalize(raw: string): string {
  return clean(raw.replace(/\b([ap])\.\s?m\b\.?/gi, '$1m'))
    .replace(/\b(what|who|how|where|it|that)'s\b/gi, '$1 is')
    .replace(U(/^(?:(?:hey|hi|ok|okay) )?zody (?=\w)/i), '')
    .replace(/^(?:please|can you|could you|would you|will you)(?: please)? (?=\S)/i, '')
    .replace(/ (?:please|for me|thanks|thank you|zody)$/i, '')
    .replace(/\b(\d+|one|two|three) and a half hours?\b/gi, (_, n: string) => `${(Number(n) || ONES[n.toLowerCase()]!) * 60 + 30} minutes`)
    .replace(/\b(?:half an hour|a half hour|half hour)\b/gi, '30 minutes')
    .replace(/\b(?:a )?quarter (?:of an |of a )?hour\b/gi, '15 minutes')
    .replace(/\ban hour and a half\b/gi, '90 minutes')
    .replace(/\b(\d+)[.,](\d+) ?(?:hours?|hrs?|h)\b/gi, (_, h: string, d: string) => `${Math.round(Number(`${h}.${d}`) * 60)} minutes`)
    .replace(/\ban? (?=(?:minute|hour)\b)/gi, '1 ')
    .replace(BEFORE_UNIT, (_, a, b, c) => String(toNumber(a, b, c)))
    .replace(AFTER_AT, (_, at: string, a, b, c) => `${at} ${toNumber(a, b, c)}`)
    .replace(/(\d)\.(\d\d)(?=\s?(?:am|pm)\b)/gi, '$1:$2')
    .replace(/\bat (\d{1,2})\.(\d\d)\b/gi, 'at $1:$2');
}

/** Süre (dakika): "25 minutes", "25-min", "1 hour 15 min", "2h". */
export function minutesIn(t: string): number | null {
  const hour = find(t, /\b(\d+)[ -]?(?:hours?|hrs?|h)\b/);
  const min = find(t, /\b(\d+)[ -]?(?:minutes?|mins?|m)\b/) ?? find(t, /\bh(?:ours?|rs?)? ?(\d+)m\b/);
  const total = (hour ? Number(hour[1]) * 60 : 0) + (min ? Number(min[1]) : 0);
  return total > 0 ? total : null;
}

const OFF = /\b(off|disable|disconnect|deactivate)\b/;
const ON = /\b(on|enable|connect|activate)\b/;

const DAYS = ['sunday', 'monday', 'tuesday', 'wednesday', 'thursday', 'friday', 'saturday'];
/** "sat" ve "sun" kısaltma sayılmaz: gerçek sözcüktür. */
const SHORT = ['', 'mon', 'tues?', 'wed', 'thu(?:rs?)?', 'fri', ''];
const MONTHS = ['jan(?:uary)?', 'feb(?:ruary)?', 'mar(?:ch)?', 'apr(?:il)?', 'may', 'june?', 'july?', 'aug(?:ust)?', 'sept?(?:ember)?', 'oct(?:ober)?', 'nov(?:ember)?', 'dec(?:ember)?'];
const MONTH = `(?:${MONTHS.join('|')})`;
const monthOf = (name: string) => MONTHS.findIndex(m => new RegExp(`^${m}$`).test(name));

interface Found {
  value: string;
  span: string;
}

/** Tarih: today, tomorrow, the day after tomorrow, in 3 days, gün adı, "25 October", "October 25th", "25/10". */
export function findDate(t: string, now: Date): Found | null {
  const today = new Date(now.getFullYear(), now.getMonth(), now.getDate());
  const day = (offset: number) => isoDate(new Date(now.getFullYear(), now.getMonth(), now.getDate() + offset));
  /** Geçmişte kalan gün gelecek yıla sayılır; olmayan gün (31 Şubat) tarih değildir. */
  const dated = (d: number, mon: number, span: string): Found | null => {
    if (mon < 0 || mon > 11 || d < 1) return null;
    let at = new Date(now.getFullYear(), mon, d);
    if (at < today) at = new Date(now.getFullYear() + 1, mon, d);
    return at.getDate() === d ? { value: isoDate(at), span } : null;
  };
  const rel: [RegExp, number][] = [
    [/\b(?:the )?day after tomorrow\b/, 2],
    [/\btomorrow(?:'s)?\b/, 1],
    [/\b(?:today(?:'s)?|tonight)\b/, 0],
  ];
  for (const [re, offset] of rel) {
    const m = find(t, re);
    if (m) return { value: day(offset), span: m[0] };
  }
  const later = find(t, /\bin (\d{1,3}) days?\b/);
  if (later) return { value: day(Number(later[1])), span: later[0] };
  const dm = find(t, new RegExp(`\\b(?:on )?(?:the )?(\\d{1,2})(?:st|nd|rd|th)?(?: of)? (${MONTH})\\b`));
  if (dm) return dated(Number(dm[1]), monthOf(dm[2]!), dm[0]);
  const md = find(t, new RegExp(`\\b(?:on )?(${MONTH}) (?:the )?(\\d{1,2})(?:st|nd|rd|th)?\\b(?!:)`));
  if (md) return dated(Number(md[2]), monthOf(md[1]!), md[0]);
  const slash = find(t, /\b(?:on )?(\d{1,2})\/(\d{1,2})\b/);
  if (slash) {
    const [a, b] = [Number(slash[1]), Number(slash[2])];
    // Gün/ay; ikinci sayı ay olamıyorsa ay/gün (Amerikan yazımı).
    return b > 12 && a <= 12 ? dated(b, a - 1, slash[0]) : dated(a, b - 1, slash[0]);
  }
  for (let i = 0; i < 7; i++) {
    const m = find(t, new RegExp(`\\b(?:on )?(?:this |next |coming )?(?:${DAYS[i]}${SHORT[i] ? `|${SHORT[i]}` : ''})\\b`));
    if (m) return { value: day((i - now.getDay() + 7) % 7 || 7), span: m[0] };
  }
  const nth = find(t, /\bon the (\d{1,2})(?:st|nd|rd|th)\b/);
  if (nth) {
    const d = Number(nth[1]);
    for (let k = d < now.getDate() ? 1 : 0; k < 12 && d >= 1 && d <= 31; k++) {
      const at = new Date(now.getFullYear(), now.getMonth() + k, d);
      if (at.getDate() === d) return { value: isoDate(at), span: nth[0] };
    }
  }
  return null;
}

const PART = '(?:in the |this )?(morning|afternoon|evening|night)|(tonight)';

/**
 * Saat: "10:30", "10am", "at 7", "at 7 in the evening", "half past 3", "noon". Günün bölümü söylenmeden 1–7 arası
 * öğleden sonra sayılır ("at 3" → 15:00); `literal` bunu kapatır (iş zamanlaması).
 */
export function findTime(t: string, literal = false): Found | null {
  const word = find(t, /\b(?:at )?(noon|midday|midnight)\b/);
  if (word) return { value: word[1] === 'midnight' ? '00:00' : '12:00', span: word[0] };
  const part = find(t, new RegExp(`\\b(?:${PART})\\b`));
  const said = part?.[1] ?? part?.[2];
  const hour = (h: number, half?: string) => {
    if (half) return h > 12 || h < 1 ? -1 : half === 'pm' ? (h % 12) + 12 : h % 12;
    if (said === 'morning') return h;
    if (said === 'afternoon' || said === 'evening') return h < 12 ? h + 12 : h;
    if (said) return h >= 5 && h < 12 ? h + 12 : h === 12 ? 0 : h;
    return !literal && h >= 1 && h <= 7 ? h + 12 : h;
  };
  const result = (h: number, min: number, span: string): Found | null => (h < 0 || h > 23 || min > 59 ? null : { value: `${pad(h)}:${pad(min)}`, span });

  const spoken = find(t, /\b(?:at )?(?:(half|quarter) past|(quarter) to) (\d{1,2})(?: ?(am|pm))?\b/);
  if (spoken) {
    const h = hour(Number(spoken[3]), spoken[4]);
    return spoken[2] ? result((h + 23) % 24, 45, spoken[0]) : result(h, spoken[1] === 'half' ? 30 : 15, spoken[0]);
  }
  for (const m of t.matchAll(U(/\b(at |by |from )?(\d{1,2})(?::(\d{2}))?(?: ?(am|pm|o'clock))?\b/g))) {
    if (!m[1] && !m[3] && !m[4]) continue;
    const after = t.slice(m.index + m[0].length);
    // "at 25 minutes", "at 50%", "25/10" saat değildir.
    if (/^(?:[ -]?(?:minutes?|mins?|hours?|hrs?|percent|days?)\b|\s?%|[/:]\d)/.test(after)) continue;
    const got = result(hour(Number(m[2]), m[4] === "o'clock" ? undefined : m[4]), Number(m[3] ?? 0), m[0]);
    if (got) return got;
  }
  return null;
}

/** Bulunan tarih ve saati (küçük harfli) yazıldığı gibi duran metinden çıkarır. */
function without(c: string, spans: (string | undefined)[]): string {
  let out = c;
  for (const s of spans) if (s) out = out.replace(new RegExp(s.replace(/[.*+?^${}()|[\]\\]/g, '\\$&'), 'i'), ' ');
  return out.replace(/\s+/g, ' ').trim();
}

const TODO_LIST = "(?:to-?do(?:'?s)?(?: ?list)?|to do list|task list|tasks|list)";
const TODO_WORD = /\b(?:to-?dos?|to do list|tasks?|my list)\b/;
const TODO = [
  /^(?:to-?do|to do)\s*:\s*(?<text>.+)$/i,
  new RegExp(`^(?:add|put|write|note|jot)(?: down)? (?<text>.+?) (?:to|on|in|onto|into) (?:my |the )?${TODO_LIST}$`, 'i'),
  new RegExp(`^(?:add|put|write) (?:to|on|in) (?:my |the )?${TODO_LIST}\\s*:?\\s*(?<text>.+)$`, 'i'),
  /^(?:add|create|make|new)(?: an?)?(?: new)? (?:to-?do|task)(?: item)?(?: to| called| named)?\s*:?\s+(?<text>.+)$/i,
];

function parseTodo(c: string): Intent | null {
  let { tag, rest } = hashTag(c);
  if (!tag) {
    const project = rest.match(/\s(?:to|for|in|on) (?:the |my )?(\S+) project\b/i);
    if (project && !/^(this|that|a|new|same)$/i.test(project[1]!)) {
      tag = project[1]!.replace(/'s$/i, '');
      rest = rest.replace(project[0], '').replace(/\s+/g, ' ').trim();
    }
  }
  const text = captured(rest, TODO);
  return text ? { kind: 'todo', text: cap(text, 'en'), ...(tag && { tag }) } : null;
}

const REMIND = /^remind me (?:to |about |of )?/i;
const EVENT_VERB = /^(?:add|schedule|create|put|book|set up|make|plan|new)\b/;

function parseEvent(c: string, t: string, now: Date): Intent | null {
  const calendar = has(t, /\b(?:calendar|agenda)\b/);
  const remind = REMIND.test(t);
  if (!calendar && !remind && !has(t, EVENT_VERB)) return null;
  const date = findDate(t, now);
  const time = findTime(t);
  if (!date && !time) {
    const text = remind ? c.replace(REMIND, '').trim() : '';
    // Zamanı olmayan hatırlatma yapılacaklara yazılır; cevap da öyle der.
    return text ? { kind: 'todo', text: cap(text, 'en') } : null;
  }
  const title = without(c, [date?.span, time?.span])
    .replace(REMIND, '')
    .replace(/\b(?:to|on|in|into) (?:my |the )?(?:calendar|agenda)\b/i, ' ')
    .replace(new RegExp(EVENT_VERB.source, 'i'), ' ')
    .replace(/\b(?:in the |this )?(?:morning|afternoon|evening|night)\b/i, ' ')
    .replace(/\s+/g, ' ')
    .trim()
    .replace(/^(?:an? )?(?:new )?(?:calendar )?(?:event|entry)(?: called| named| for)?\b\s*:?/i, '')
    .trim()
    .replace(/^(?:an?|the|to) /i, '')
    .replace(/(?: (?:at|on|for|from|by|to))+$/i, '')
    .trim();
  return { kind: 'event', title: cap(title, 'en') || 'Event', date: date?.value ?? isoDate(now), time: time?.value ?? null };
}

function parse(raw: string, now: Date): Intent {
  const c = normalize(raw);
  const t = c.toLowerCase();
  if (!t) return { kind: 'unknown' };
  const words = t.split(' ').length;

  // Onay sözle verilmez: "yes", "approve" karttaki düğmeye yönlendirilir.
  if (has(t, /^(yes|yeah|yep|sure|go ahead|do it|(ok |okay |yes )?(approve|allow|accept|confirm)( it| this| that| all)?|approved)$/)) return { kind: 'talk', topic: 'approve' };

  // Sohbet
  if (has(t, /^(hello|hi|hey|hiya|yo|zody|good (morning|afternoon|evening))( there)?( zody)?$/)) return { kind: 'talk', topic: 'hello' };
  if (has(t, /^(how are you( doing)?( today)?|how is it going|what is up|sup)$/)) return { kind: 'talk', topic: 'mood' };
  if (has(t, /^(thanks?( you)?( so much| a lot)?|thx|ty|cheers|great|awesome|nice|perfect|good job|well done)( zody)?$/)) return { kind: 'talk', topic: 'thanks' };
  if (has(t, /^(help|help me|commands?|(show|list)( me)?( the| your)? commands)$|\bwhat (can|do) you (do|know|understand)\b/)) return { kind: 'talk', topic: 'help' };
  if (has(t, /\b(who are you|what is your name|what are you)$/)) return { kind: 'talk', topic: 'who' };

  // "run {ad}" kayıtlı işi çağırır: adındaki "timer", "today" gibi söz komut sanılmaz.
  if (has(t, /^run\b/) && !minutesIn(t) && !has(t, /^run (?:an? |the |my )?(?:timer|countdown|pomodoro|focus(?: mode)?)$/)) return { kind: 'unknown' };

  // Yapılacak: "add buy new song to my to-dos" müzik değildir, liste adı açıkça geçer.
  const todo = parseTodo(c);
  if (todo) return todo;

  // Ayar sayfaları ("open bluetooth settings") radyodan önce.
  if (has(t, /\b(settings?|preferences|options)\b/)) {
    if (has(t, /\b(wi-?fi|wireless|network)\b/)) return { kind: 'page', page: 'wifi' };
    if (has(t, /\bbluetooth\b/)) return { kind: 'page', page: 'bluetooth' };
    if (has(t, /\b(sound|audio|volume|speakers?)\b/)) return { kind: 'page', page: 'sound' };
    if (has(t, /\bnight ?light\b/)) return { kind: 'page', page: 'nightlight' };
    if (has(t, /\bnotifications?\b/)) return { kind: 'page', page: 'notifications' };
    if (has(t, /\b(open|show|go to|launch|zodyvel|app)\b/) || words === 1) return { kind: 'open', target: 'settings' };
  }
  if (has(t, /\btask manager\b/)) return { kind: 'open', target: 'taskManager' };
  if (has(t, /\bdata (folder|directory)\b/)) return { kind: 'open', target: 'dataFolder' };

  // Sorular (eylemden önce).
  if (has(t, /\bwhat time is it\b|\bwhat is the time\b|^(the )?time( now)?$|\bcurrent time\b/)) return { kind: 'ask', topic: 'time' };
  if (has(t, /\bwhat day is (it|today)\b|\b(what is|what) (the |today's )?date\b|^(the )?date$|^today's date$/)) return { kind: 'ask', topic: 'date' };
  if (has(t, /\bhow (much time|much longer|long|many minutes)\b.*\b(left|remaining|longer|go|timer)\b|\b(time|minutes) (left|remaining)\b/)) return { kind: 'ask', topic: 'timer' };
  if (has(t, /\b(battery|charge)\b/) && !has(t, OFF) && !has(t, ON)) return { kind: 'ask', topic: 'battery' };
  if (has(t, /\bwhat is (this|that|the|currently |now )?.*\b(song|playing|track)\b|\b(what|which) (song|track|music)\b|\bnow playing\b|\bwho (sings|is singing)\b/)) return { kind: 'ask', topic: 'music' };
  if (has(t, /\bapprovals?\b/) && has(t, /\b(any|pending|waiting|how many|what|show|are there|open)\b/)) return { kind: 'ask', topic: 'approvals' };
  if (has(t, /\b(claude|codex|agents?|sessions?)\b/) && words <= 8 && has(t, /\b(what is|what are|how is|how are|how many|who is|status|doing|done|finished|working|running|waiting|busy)\b/)) return { kind: 'ask', topic: 'agents' };
  if (has(t, TODO_WORD) && has(t, /\b(what|which|show|list|how many|any|see|read)\b/) && !has(t, /\badd\b/)) return { kind: 'ask', topic: 'todos' };
  const asksDay = has(t, /\b(what|anything|do i have|am i|show|schedule|agenda|calendar|plans?|events?|meetings?|next)\b/) && !has(t, EVENT_VERB) && !has(t, /^(remind|show me how)\b/);
  if (asksDay && has(t, /\btomorrow\b/) && !findTime(t)) return { kind: 'ask', topic: 'tomorrow' };
  if (asksDay && !findTime(t) && (has(t, /\btoday\b/) || has(t, /\b(what is|what are|show)\b.*\b(schedule|agenda|calendar|plans|next (event|meeting|up))\b|^(my )?(schedule|agenda|calendar)$|^next (event|meeting)$|\bwhat is (on|next|up next)$/)))
    return { kind: 'ask', topic: 'today' };

  // Odak (Pomodoro), zamanlayıcıdan önce.
  if (has(t, /\b(focus|pomodoro)\b/) && words <= 7) return { kind: 'focus', on: !has(t, /\b(stop|end|finish|quit|exit|cancel|leave|off|disable)\b/) };

  // Zamanlayıcı
  const timerWord = has(t, /\b(timers?|countdown|stopwatch|alarm)\b/);
  const minutes = minutesIn(t);
  if (timerWord || (minutes && has(t, /^(set|start|count( down)?|time|remind me in)\b/))) {
    if (has(t, /\b(reset|cancel|clear|delete|remove|off|end)\b/)) return { kind: 'timerOp', op: 'reset' };
    if (has(t, /\b(stop|pause|hold)\b/)) return { kind: 'timerOp', op: 'pause' };
    if (minutes) return { kind: 'timer', minutes };
    if (has(t, /\b(start|resume|continue|unpause)\b/)) return { kind: 'timerOp', op: 'start' };
    // "set an alarm for 7am": kurulamayan şeye zamanlayıcı cevabı verilmez.
    if (!findTime(t)) return { kind: 'ask', topic: 'timer' };
  }

  // Tema
  if (has(t, /\b(dark|night) ?(theme|mode)\b/)) return { kind: 'dark', on: !has(t, /\b(off|disable|deactivate|exit|leave)\b/) };
  if (has(t, /\b(light|bright) ?(theme|mode)\b/)) return { kind: 'dark', on: false };

  // Wi-Fi / Bluetooth (onaylı)
  const radio = has(t, /\bbluetooth\b/) ? 'bluetooth' : has(t, /\b(wi-?fi|wireless)\b/) ? 'wifi' : null;
  if (radio && words <= 6 && (has(t, OFF) || has(t, ON))) return { kind: 'radio', radio, on: !has(t, OFF) };

  // Ses düzeyi. "turn the music down" da ses düzeyidir; "turn the music off" müziktir.
  const musicWord = has(t, /\b(music|songs?|tracks?|spotify|playlist)\b/);
  const soundWord = has(t, /\b(volume|sound|audio|speakers?)\b/);
  const up = has(t, /\b(louder|raise|increase|boost|higher)\b|\b(volume|sound|music|it) up\b|\bturn up\b/);
  const down = has(t, /\b(quieter|softer|lower|decrease|reduce)\b|\b(volume|sound|music|it) down\b|\bturn down\b/);
  if (has(t, /\bunmute\b/)) return { kind: 'volume', op: 'unmute' };
  if (has(t, /\b(mute|silence)\b/)) return { kind: 'volume', op: 'mute' };
  if (soundWord || ((up || down) && (musicWord || words <= 4))) {
    const pct = find(t, /\b(\d{1,3})\b/);
    const level = pct ? Number(pct[1]) : null;
    // "increase the volume by 10" bir düzey değil, adımdır.
    if (level !== null && level <= 100 && !has(t, /\bby \d/)) return { kind: 'volume', op: 'set', level };
    if (up) return { kind: 'volume', op: 'up' };
    if (down) return { kind: 'volume', op: 'down' };
    if (has(t, /\b(off|cut|kill|stop)\b/)) return { kind: 'volume', op: 'mute' };
    if (has(t, /\b(on|back)\b/)) return { kind: 'volume', op: 'unmute' };
    if (has(t, /\b(max|maximum|full)\b/)) return { kind: 'volume', op: 'set', level: 100 };
  }

  // Müzik
  if ((musicWord && has(t, /\b(next|skip)\b/)) || has(t, /^(next|skip)( one| this| it| this one)?$/)) return { kind: 'music', op: 'next' };
  if ((musicWord && has(t, /\b(previous|last|go back|back)\b/)) || has(t, /^(previous( one)?|go back|back)$/)) return { kind: 'music', op: 'prev' };
  if (musicWord && words <= 7) {
    if (has(t, /\b(stop|pause|off|hold|halt)\b/)) return { kind: 'music', op: 'pause' };
    if (has(t, /\b(play|resume|continue|start|on|unpause)\b/)) return { kind: 'music', op: 'play' };
  }

  // Takvim ("remind me to …" dahil)
  const event = parseEvent(c, t, now);
  if (event) return event;

  // Tek sözcük: müzik mi zamanlayıcı mı sohbet katmanı karar verir.
  if (has(t, /^(stop|pause|stop it|pause it|hold on|wait|shush|quiet)$/)) return { kind: 'pause' };
  if (has(t, /^(resume|continue|play|start|unpause|go on|keep going|carry on)$/)) return { kind: 'resume' };

  return { kind: 'unknown' };
}

/** "every Monday", "weekdays at 8:30", "every Friday at 6pm". Gün yoksa null. */
function when(text: string): JobWhen | null {
  const t = normalize(text).toLowerCase();
  let days = 0;
  // `days` biti Pazartesi'den, DAYS Pazar'dan başlar.
  DAYS.forEach((d, i) => has(t, new RegExp(`\\b${d}s?\\b`)) && (days |= 1 << ((i + 6) % 7)));
  if (has(t, /\b(weekdays?|(work|working) ?days?)\b/)) days |= WEEKDAYS;
  else if (has(t, /\bweekends?\b/)) days |= WEEKEND;
  else if (!days && has(t, /\b(every ?day|daily|each day|(every|each) (morning|afternoon|evening|night))\b/)) days = EVERY;
  else if (!days && has(t, /\b((every|each) week|weekly|once a week)\b/)) days = 1; // gün söylenmediyse Pazartesi
  if (!days) return null;
  const time = findTime(t, true);
  if (time) return { days, hour: Number(time.value.slice(0, 2)), minute: Number(time.value.slice(3)) };
  // Saat söylenmiş ama olmayan bir saatse ("at 25") tahmin edilmez.
  if (has(t, /\bat \d/)) return null;
  return { days, hour: has(t, /\bevening\b/) ? 18 : has(t, /\bnight\b/) ? 21 : has(t, /\bafternoon\b/) ? 14 : 9, minute: 0 };
}

function save(raw: string): { when: JobWhen | null; name: string | null } | null {
  const t = normalize(raw).toLowerCase();
  if (!has(t, /^(do|run|save|repeat|remember|make|schedule|start) (this|that|it|the last (job|one))\b/)) return null;
  if (!has(t, /\b(save|remember|every|each|daily|weekly|weekdays?|weekends?|template)\b/) || has(t, TODO_WORD) || has(t, /\bcalendar\b/)) return null;
  const quoted = raw.match(/\b(?:as|called|named)\s+["“'‘]([^"”’]{2,40})["”'’]/i);
  const named = raw.match(/\b(?:as|called|named)\s+(?!an?\s|template\b)(.{2,40}?)(?=\s+(?:every|each|on|at|daily|weekly)\b|[.!]?$)/i);
  const name = (quoted?.[1] ?? named?.[1] ?? '').trim();
  // Addaki gün ("Friday report") zamanlama değildir.
  return { when: when(raw.replace(name, ' ')), name: name || null };
}

const en: Grammar = {
  id: 'en',
  examples: ['25 minute timer', 'Pause the music', 'What is Claude doing?', 'Add a meeting tomorrow at 10', 'Turn the volume down', "What's on today?"],
  parse,
  when,
  save,
  job: {
    fork: /\bfork/,
    issue: /\b(issue|bug report)/,
    pull: /\bprs?\b|\bpull requests?\b/,
    review: /\b(review|analy[sz]e|analysis|summari[sz]e|summary|check|look (at|into|over|through)|scan|list|evaluate|go (through|over)|what|any|show|report)\b/,
    report: /\b(projects?|repos?|repository|repositories) status\b|\bstatus (report|of (my|the|all) )|\bweekly report\b|\bhow are my (projects|repos|repositories)\b/,
    prefix: /^(?:zody\s*[,:]?\s*)?(?:job|task)\s*:\s*(?<text>.+)$/is,
    cue: /\bin the background\b|\bresearch\b/,
    all: /\b(my (projects|repos|repositories|forks)|all|every)\b/,
    run: /\b(run|start|do|repeat|again|launch)\b/,
  },
  computer: [
    /\bfull ?screen\b/,
    /\bon (my|the) screen\b/,
    /\b(move|use) (my |the )?mouse\b/,
    /\bclick\b/,
    /\btype\b.+\b(in|into)\b/,
    /\b(use|control) (my|the|this) (computer|pc|laptop)\b/,
    /\bremote control\b/,
    /\b(open|start|launch)\b.*\b(youtube|chrome|browser|notepad|word|excel)\b.*\b(and|then)\b.*\b(type|write|play|pick|select|save|search)\b/,
  ],
  long: /\b(write|plan|analy[sz]|summar|compar|explain|design|fix|code|translat|idea)/,
};
export default en;
