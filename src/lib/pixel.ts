// Piksel teması (design/piksel/piksel-tema.html, 24.12.2026): renk tablosu, kare haritalar ve haritayı tek SVG
// yoluna çeviren işlevler. Saf veri ve fonksiyonlar (tests/pixel.test.ts); Svelte içe aktarmaz, DOM'a dokunmaz.
//
// Haritalar kendi çizimimiz: her satır bir dizgi, '#' dolu kare. Yol bir kez hesaplanıp saklanır.
import type { PixelToneId, ZodyMood } from './types';

// ---- Renkler ----

/** "r g b" biçiminde renk: saydamlık kullanıldığı yerde eklenir. */
type Rgb = `${number} ${number} ${number}`;

export interface PixelTone {
  id: PixelToneId;
  name: string;
  note: string;
  accent: string;
  accentSoft: string;
  accent2: string;
  onAccent: string;
  /** Seçili öğenin çevresindeki ışık. */
  glow: Rgb;
  /** Kart zemini (yarı saydam: alttaki kareler hafifçe görünür). */
  card: string;
  /** Seçili öğenin zemini, soldan sağa. */
  hi: string;
  hi2: string;
  /** Ada zemini: yukarıdan aşağı üç durak. */
  sky: readonly [string, string, string];
  /** Zemindeki iki yumuşak ışık ve küçük kareler. */
  haze: Rgb;
  dot: Rgb;
  /** Sekme simgeleri kendi renginde; değilse hepsi tek renk. */
  colorTabs: boolean;
  /** Kış: açık adada kar yağar (island/parts/PixelSnow.svelte), Zody bere ve atkı takar. */
  effect?: 'snow';
}

/** Piksel renkleri (Ayarlar › Görünüm düğmeleri de bu sırada). İlki varsayılan. Kimlikler Rust `PIXEL_TONES` ile aynı. */
export const PIXEL_TONES: readonly PixelTone[] = [
  {
    id: 'silver',
    name: 'Gümüş',
    note: 'gümüş + buz mavisi ışık',
    accent: '#8fa8ff',
    accentSoft: '#c5d1ff',
    accent2: '#9fe8ff',
    onAccent: '#0d1540',
    glow: '110 140 255',
    card: 'rgb(17 18 32 / 0.74)',
    hi: '#3a4068',
    hi2: '#54566b',
    sky: ['#08090f', '#0d0f1b', '#141729'],
    haze: '92 122 255',
    dot: '160 178 255',
    colorTabs: false,
  },
  {
    id: 'candy',
    name: 'Şeker',
    note: 'pembe, renkli simgeler',
    accent: '#ff9fcf',
    accentSoft: '#ffd0e7',
    accent2: '#ffd99a',
    onAccent: '#3a0f26',
    glow: '255 130 196',
    card: 'rgb(27 18 37 / 0.74)',
    hi: '#5c3a63',
    hi2: '#675468',
    sky: ['#0b0812', '#150e20', '#22162f'],
    haze: '255 120 186',
    dot: '255 190 230',
    colorTabs: true,
  },
  {
    id: 'winter',
    name: 'Kış',
    note: 'buz mavisi, karlı',
    accent: '#7fd2ff',
    accentSoft: '#cdefff',
    accent2: '#a9f0f5',
    onAccent: '#06263c',
    glow: '112 204 255',
    card: 'rgb(10 31 50 / 0.76)',
    hi: '#1f5478',
    hi2: '#4a7d9b',
    sky: ['#06121f', '#0a2238', '#123a58'],
    haze: '120 205 255',
    dot: '176 228 255',
    colorTabs: false,
    effect: 'snow',
  },
];

export const pixelToneById = (id: string | undefined): PixelTone => PIXEL_TONES.find(t => t.id === id) ?? PIXEL_TONES[0]!;

/** Rengin CSS değişkenleri (styles/pixel.css okur). */
export function toneVars(t: PixelTone): Record<`--${string}`, string> {
  return {
    '--accent': t.accent,
    '--accent-soft': t.accentSoft,
    '--accent-2': t.accent2,
    '--on-accent': t.onAccent,
    // Kapalı hap her renkte siyah; açık adanın zeminini PixelGround çizer.
    '--island': '#000',
    '--bg': t.sky[0],
    '--px-glow': t.glow,
    '--px-card': t.card,
    '--px-hi': t.hi,
    '--px-hi2': t.hi2,
    '--px-sky': t.sky[1],
  };
}

// ---- Kare haritadan SVG yolu ----

const rows = (s: string): string[] => s.trim().split(/\s+/);
const num = (n: number): string => String(+n.toFixed(3));

/** Haritadaki `on` karakterlerini tek yola çevirir. `cell` kare aralığı, `fill` karenin aralığa oranı. */
export function cells(map: readonly string[], cell: number, on = '#', x0 = 0, y0 = 0, fill = 0.84): string {
  const side = num(cell * fill);
  let d = '';
  map.forEach((line, y) => {
    for (let x = 0; x < line.length; x++) if (on.includes(line[x]!)) d += `M${num(x0 + x * cell)} ${num(y0 + y * cell)}h${side}v${side}h-${side}z`;
  });
  return d;
}

// ---- Simgeler: 11 kare (sekmeler, karolar) ve 7 kare (düğmeler) ----

const MAPS = {
  // 11 kare
  ai: '.#########. #.........# #.........# #..#...#..# #..#...#..# #..#...#..# #.........# #.........# .#########.',
  chat: '.#########. #.........# #.........# #.#..#..#.# #.........# #.........# .#########. ..##....... ..#........',
  music: '....####### ....####### ....#.....# ....#.....# ....#.....# ....#.....# ..###...### .####..#### .###...###.',
  sun: '.....#..... .#.......#. ....###.... ...#####... #..#####..# ...#####... ....###.... .#.......#. .....#.....',
  todo: '...#....... #.#..###### .#......... ........... ........... ...#....... #.#..###### .#.........',
  meter: '...#####... ..#.....#.. .#.....#.#. #.....#...# #....#....# #...##....# .#.......#.',
  cal: '..#.....#.. ########### #.#.....#.# ########### #.........# #.#.#.#.#.# #.........# #.#.#.#...# ###########',
  moon: '...###..... ..###....#. .###....### .###.....#. ####....... ####....... #####...... .#####...## .########## ..########. ....####...',
  mail: '########### ##.......## #.#.....#.# #..#...#..# #...#.#...# #....#....# #.........# #.........# ###########',
  branch: '.##........ .##....##.. .#.....##.. .#.....#... .#....##... .#####..... .#......... .##........ .##........',
  shelf: '..#######.. .#.......#. .#.......#. #.........# ####...#### #..#...#..# #..#####..# #.........# .#########.',
  pc: '.#########. #.........# #.........# #.........# #.........# #.........# .#########. ....###.... ....###.... ..#######..',
  pin: '...#####... ....###.... ....###.... ....###.... ..#######.. .#########. .....#..... .....#..... .....#.....',
  set: '......###.. #####.###.# ......###.. ........... ........... ..###...... #.###.##### ..###......',
  find: '...####.... ..#....#... .#......#.. .#......#.. .#......#.. .#......#.. ..#....#... ...####.#.. .........#. ..........#',
  more: '.#...#...#.',
  globe: '...#####... ..#..#..#.. .#...#...#. .#...#...#. .#########. .#...#...#. .#...#...#. ..#..#..#.. ...#####...',
  vol: '....#...... ...##...#.. .####.#..#. .####..#.#. .####..#.#. .####.#..#. ...##...#.. ....#......',
  volLow: '....#...... ...##...... .####.#.... .####..#... .####..#... .####.#.... ...##...... ....#......',
  mute: '....#...... ...##...... .####.#...# .####..#.#. .####...#.. .####..#.#. ...##.#...# ....#......',
  wifi: '..#######.. .#.......#. #..#####..# ..#.....#.. ....###.... ...#...#... .....#..... .....#.....',
  bt: '.....#..... .....##.... ..#..#.#... ...#.#.#... ....###.... .....#..... ....###.... ...#.#.#... ..#..#.#... .....##.... .....#.....',
  half: '...#####... ..#..####.. .#...#####. .#...#####. .#...#####. .#...#####. .#...#####. ..#..####.. ...#####...',
  bell: '.....#..... ...#####... ..#######.. ..#######.. ..#######.. ..#######.. .#########. ........... ....###....',
  bag: '...#####... ...#...#... ########### #.........# #.........# ####.#.#### #...###...# #.........# ###########',
  book: '####...#### #...#.#...# #....#....# #....#....# #....#....# #....#....# #....#....# #####.##### ....###....',
  pad: '..#######.. .#.......#. #..#......# #.###...#.# #..#...#..# #.........# #..#####..# .##.....##.',
  leaf: '........### .....###### ...#######. ..######.#. .######.##. .#####.###. .####.###.. .###.###... ..#.###.... .#......... #..........',
  spark: '.....#..... .....#..... ....###.... ########### .#########. ..#######.. ..#######.. ..###.###.. .##.....##.',
  file: '.######.... .#....##... .#....###.. .#......#.. .#.####.#.. .#......#.. .#.####.#.. .#......#.. .########..',
  folder: '####....... #...#...... ########### #.........# #.........# #.........# #.........# ###########',
  tray: '.....#..... .....#..... .....#..... ...#.#.#... ....###.... .....#..... ........... #.........# #.........# ###########',
  eye: '...#####... .##.....##. #...###...# #...###...# #...###...# .##.....##. ...#####...',
  // Dock
  start: '.####.####. .####.####. .####.####. .####.####. ........... .####.####. .####.####. .####.####. .####.####.',
  power: '.....#..... .....#..... ..#..#..#.. .#...#...#. .#...#...#. .#.......#. .#.......#. ..#.....#.. ...#####...',
  // Dock panelleri
  head: '...#####... ..#.....#.. .#.......#. .#.......#. ###.....### ###.....### ###.....### ###.....### .##.....##.',
  box: '..#######.. ..#.....#.. ..#..#..#.. ..#.....#.. ..#.###.#.. ..#.#.#.#.. ..#.###.#.. ..#.....#.. ..#######..',
  exit: '######..... #.......... #......#... #.......#.. #..######## #.......#.. #......#... #.......... ######.....',
  flake: '.....#..... .#.#.#.#.#. ..#..#..#.. .#.#.#.#.#. ....###.... ########### ....###.... .#.#.#.#.#. ..#..#..#.. .#.#.#.#.#. .....#.....',
  win: '########### #.#.#.....# ########### #.........# #.........# #.........# #.........# #.........# ###########',
  shield: '.....#..... ..#######.. .#########. .####.####. .###...###. .####.####. .#########. ..#######.. ...#####... .....#.....',
  unpin: '#..#####... .#..###.... ..#.###.... ...#.##.... ..##.#.##.. .#####.###. .....##.... .....#.#... .....#..#..',
  drop: '.....#..... ....###.... ....###.... ...#####... ..#######.. .##.######. .##.######. .##.######. .###..####. ..#######.. ...#####...',
  undo: '##.#####... ###.....#.. ####.....#. .........#. .#.......#. .#.......#. ..#.....#.. ...#####...',
  // Başlat menüsü
  home: '.....#..... ....#.#.... ...#...#... ..#.....#.. .#.......#. #.#.....#.# ..#.....#.. ..#.###.#.. ..#.#.#.#.. ..###.###..',
  lock: '...#####... ..#.....#.. ..#.....#.. .#########. .#.......#. .#...#...#. .#...#...#. .#.......#. .#########.',
  restart: '...#####.## ..#.....### .#.....#### .#......... .#.......#. .#.......#. ..#.....#.. ...#####...',
  clock: '...#####... ..#.....#.. .#...#...#. .#...#...#. .#...###.#. .#.......#. .#.......#. ..#.....#.. ...#####...',
  timer: '....###.... .....#...#. ...#####... ..#.....#.. .#...#...#. .#...#...#. .#...#...#. .#.......#. ..#.....#.. ...#####...',
  image: '.#########. #.........# #.##......# #.##...#..# #.....###.# #..#.####.# #.#######.# #.........# .#########.',
  download: '.....#..... .....#..... .....#..... .#...#...#. ..#..#..#.. ...#.#.#... ....###.... .....#..... ........... .#########.',
  equals: '.#########. .#########. ........... ........... .#########. .#########.',
  edit: '........##. .......#..# ......#..#. .....#..#.. ....#..#... ...#..#.... ..#..#..... .#..#...... .###....... .#.........',
  chart: '........##. ........##. ....##..##. ....##..##. ....##..##. .##.##..##. .##.##..##. .##.##..##. ........... ###########',
  fork: '.##........ #..#....##. .##....#..# .#......##. .#......#.. .#.....#... .######.... .#......... .##........ #..#....... .##........',
  check: '.#########. #.........# #.......#.# #......##.# #.#...##..# #.##.##...# #..###....# #...#.....# .#########.',
  partDay: '....#...... .#.....#... ...###..... ..##..###.. #.##.#...#. ..#.#.....# ...#......# ..#.......# ..#.......# ...#######.',
  partNight: '..##....... .##........ .##..###... ..####..#.. ..#.#....#. .#........# .#........# ..########.',
  cloud: '....###.... ...#...##.. ..#......#. .##......#. #.........# #.........# .#########.',
  fog: '..#######.. ........... #########.. ........... ..######### ........... .#######...',
  rain: '...####.... ..#....##.. .#.......#. .#.......#. ..#######.. ........... ..#..#..#.. .#..#..#...',
  snow: '...####.... ..#....##.. .#.......#. .#.......#. ..#######.. ........... ..#...#.... ....#...#..',
  storm: '...####.... ..#....##.. .#.......#. .#.......#. ..#######.. .....##.... ....##..... .....##.... ....#......',
  // Arama kartı (island/parts/CallGlyph.svelte)
  mic: '....###.... ....###.... ....###.... ..#.###.#.. ..#.###.#.. ..#.###.#.. ..##...##.. ...#####... .....#..... .....#..... ...#####...',
  hang: '........... ........... ........... ..#######.. .#########. ###.....### ###.....### ##.......## ........... ........... ...........',
  answer: '..##....... .####...... .####...... .###....... .##........ .###....... ..###..##.. ...#######. ....######. .....####.. ...........',
  // 7 kare
  ok: '......# .....## #...##. ##.##.. .###... ..#....',
  x: '##...## .##.##. ..###.. ..###.. .##.##. ##...##',
  say: '.#####. #.....# #.#.#.# #.....# .#####. .##.... .#.....',
  dir: '###.... #..#### #.....# #.....# #.....# #######',
  code: '..#.#.. .#...#. #.....# .#...#. ..#.#..',
  term: '#...... .#..... ..#.... .#..... #..####',
  doc: '.####.. .#..##. .#...#. .#.#.#. .#...#. .#####.',
  bang: '..###.. ..###.. ..###.. ..###.. ....... ..###.. ..###..',
  point: '....... ....... ..###.. ..###.. ..###.. ....... .......',
  bars: '.....#. ..#..#. ..#..#. #.#..#. #.#..#. #######',
  send: '...#... ....#.. .....#. ####### .....#. ....#.. ...#...',
  prev: '#....#. #...##. #..###. #.####. #..###. #...##. #....#.',
  next: '.#....# .##...# .###..# .####.# .###..# .##...# .#....#',
  pause: '.##.##. .##.##. .##.##. .##.##. .##.##. .##.##. .##.##.',
  play: '.#..... .###... .#####. .###### .#####. .###... .#.....',
  cam: '..###.. ####### #..#..# #.#.#.# #..#..# #######',
  crop: '.#..... ######. .#...#. .#...#. .#...#. .###### .....#.',
  up: '...#... ..###.. .##.##. ##...##',
  down: '#.....# .#...#. ..#.#.. ...#...',
  ne: '.###### .....## ....#.# ...#..# ..#.... .#..... #......',
  loop: '..###.# .#...## #...### #...... #.....# .#...#. ..###..',
  pen: '....##. ...#### ..####. .####.. ####... ###.... #......',
  left: '....#.. ...#... ..#.... ...#... ....#..',
  right: '..#.... ...#... ....#.. ...#... ..#....',
  plus: '...#... ...#... ...#... ####### ...#... ...#... ...#...',
  star: '...#... ...#... ..###.. ####### ..###.. ...#... ...#...',
  note: '...#### ...#### ...#... ...#... .###... ####... .##....',
  zz: '####... ..#.... .#..### ####..# .....#. ....###',
} as const;

export type PixelIcon = keyof typeof MAPS;
export const PIXEL_ICONS = Object.keys(MAPS) as PixelIcon[];
export const iconRows = (name: PixelIcon): string[] => rows(MAPS[name]);

const icons = new Map<string, { n: 7 | 11; d: string }>();
/** Simgenin ızgarası (viewBox 0 0 n n) ve yolu; dikeyde ortalı. `cut`: üstü çizili; köşegen dolu, iki yanı boş. */
export function iconPath(name: PixelIcon, cut = false): { n: 7 | 11; d: string } {
  const key = cut ? `${name}/` : name;
  let hit = icons.get(key);
  if (!hit) {
    const map = iconRows(name);
    const n = map[0]!.length === 11 ? 11 : 7;
    const top = Math.round((n - map.length) / 2);
    const line = (y: number) => [...(map[y - top] ?? '.'.repeat(n))].map((c, x) => (x === y ? '#' : Math.abs(x - y) === 1 ? '.' : c)).join('');
    hit = { n, d: cut ? cells(Array.from({ length: n }, (_, y) => line(y)), 1) : cells(map, 1, '#', 0, top) };
    icons.set(key, hit);
  }
  return hit;
}

/** Sekme simgeleri (TabIcon adları) ve renkli sekmelerdeki renkleri. */
export const PIXEL_TABS: Readonly<Record<string, { icon: PixelIcon; color: string }>> = {
  ai: { icon: 'ai', color: '#ffb38a' },
  zody: { icon: 'chat', color: '#b9a6ff' },
  music: { icon: 'music', color: '#ff9fc6' },
  today: { icon: 'sun', color: '#ffd97a' },
  todos: { icon: 'todo', color: '#8fe8b4' },
  meters: { icon: 'meter', color: '#ff9d9d' },
  agenda: { icon: 'cal', color: '#8fc6ff' },
  modes: { icon: 'moon', color: '#c7b4ff' },
  mail: { icon: 'mail', color: '#8fc6ff' },
  github: { icon: 'branch', color: '#cfd6ea' },
  shelf: { icon: 'shelf', color: '#ffc39a' },
  pc: { icon: 'pc', color: '#8be6e0' },
  apps: { icon: 'pin', color: '#ff9fc6' },
  search: { icon: 'find', color: '#cfd6ea' },
  settings: { icon: 'set', color: '#cfd6ea' },
  more: { icon: 'more', color: '#cfd6ea' },
};

// ---- Zody ----
// Büyükte 21×15, küçükte 13×9 kare. f çerçeve, k ekran, e göz, m ağız, c yanak. Yüz haritaları yalnız ekranın içi:
// büyükte 17 sütun × 7 satır (ekranın 3.–9. satırı), küçükte 11 × 6.

const FACE_BIG: Record<ZodyMood, string> = {
  idle: '................. ....ee.....ee.... ....ee.....ee.... ....ee.....ee.... ....ee.....ee.... .cc...m...m...cc. .cc....mmm....cc.',
  working: '................. ....ee.....ee.... ....ee.....ee.... ....ee.....ee.... ................. .cc...........cc. .cc....mmm....cc.',
  attention: '....ee.....ee.... ...eeee...eeee... ...eeee...eeee... ...eeee...eeee... ....ee.....ee.... .cc....mmm....cc. .cc....mmm....cc.',
  done: '................. ....ee.....ee.... ...e..e...e..e... ...e..e...e..e... ................. .cc...m...m...cc. .cc....mmm....cc.',
  error: '................. ...e..e...e..e... ....ee.....ee.... ....ee.....ee.... ...e..e...e..e... .cc....mmm....cc. .cc...m...m...cc.',
  music: '................. ....ee.....ee.... ...e..e...e..e... ................. ................. .cc...mmmmm...cc. .cc....mmm....cc.',
  sleep: '................. ................. ...e..e...e..e... ....ee.....ee.... ................. .cc.....m.....cc. .cc...........cc.',
};
const HAPPY = '........... ..ee...ee.. .e..e.e..e. ........... .c..mmm..c. ...........';
const CALM = '........... ..ee...ee.. ..ee...ee.. ..ee...ee.. .c...m...c. ...........';
const FACE_SMALL: Record<ZodyMood, string> = {
  idle: CALM,
  working: CALM,
  attention: '..ee...ee.. ..ee...ee.. ..ee...ee.. ..ee...ee.. .c..mmm..c. ...........',
  done: HAPPY,
  error: '........... .e.e...e.e. ..e.....e.. .e.e...e.e. .c..mmm..c. ...........',
  music: HAPPY,
  sleep: '........... ........... .e..e.e..e. ..ee...ee.. .c.......c. ...........',
};

export type ZodySize = 'big' | 'small' | 'bare';
/** Bu boydan (px) büyük Zody 21 karelik haritayla çizilir. */
export const ZODY_BIG = 36;
export const faceRows = (mood: ZodyMood, big: boolean): string[] => rows((big ? FACE_BIG : FACE_SMALL)[mood]);

/** Kısa süreli ifadeler ve yorgunluk en yakın hâlin haritasını kullanır. */
export function pixelMood(mood: ZodyMood, exp: string | null, drowsy = false): ZodyMood {
  if (exp === 'ouch' || exp === 'dizzy') return 'error';
  if (exp === 'wink') return 'done';
  if (exp === 'pout') return 'attention';
  return drowsy ? 'sleep' : mood;
}

export interface ZodyPaths {
  frame: string;
  screen: string;
  cheek: string;
  mouth: string;
  eyes: string;
}

const zodys = new Map<string, ZodyPaths>();
/** Zody'nin 100×100 alandaki yolları. `bare` yalnız göz ve ağız (kapalı hap). */
export function zodyPaths(mood: ZodyMood, size: ZodySize): ZodyPaths {
  const key = `${mood}-${size}`;
  let hit = zodys.get(key);
  if (hit) return hit;
  if (size === 'bare') {
    const map = faceRows(mood, false);
    const at = (on: string) => cells(map, 9, on, 0.5, 26, 0.94);
    hit = { frame: '', screen: '', cheek: '', mouth: at('m'), eyes: at('e') };
  } else {
    const big = size === 'big';
    const w = big ? 21 : 13;
    const edge = big ? 2 : 1;
    const inner = w - edge * 2;
    const blank = '.'.repeat(inner);
    const face = faceRows(mood, big);
    const screen = big ? [blank, blank, ...face, blank, blank] : [...face, blank];
    const side = 'f'.repeat(edge);
    const caps = big ? [`..${'f'.repeat(17)}..`, `.${'f'.repeat(19)}.`] : [`.${'f'.repeat(11)}.`];
    const map = [...caps.map(l => l.replace(/\./g, ' ')), ...screen.map(l => side + l + side), ...caps.reverse().map(l => l.replace(/\./g, ' '))];
    const c = 100 / w;
    const at = (on: string) => cells(map, c, on, 0, c * (big ? 3 : 2), big ? 0.86 : 0.9);
    // Ekran kareleri göz ve ağzın altında da var: göz kırpınca ya da bakış kayınca delik kalmaz.
    hit = { frame: at('f'), screen: at('.emc'), cheek: at('c'), mouth: at('m'), eyes: at('e') };
  }
  zodys.set(key, hit);
  return hit;
}

// Kış renginde Zody'nin beresi, büyükte atkısı da var: 1 örgü, 2 koyu örgü, 3 ponpon, kenar ve püskül. Zody ile aynı kare
// aralığında, alanın bir kare üstünden başlar.
const HAT_BIG =
  '.........333......... ........33333........ .........333......... ......112111211...... ....1121112111211.... ...112111211121112... ..33333333333333333.. ..33333333333333333.. ' +
  `${'.'.repeat(21)} `.repeat(9) +
  '.1133113311331133111. ..11331133113311331.. ..............1133... ..............1133... ..............1.1.3..';
const HAT_SMALL = '.....333..... .....333..... ...1121211... ..112121211.. .33333333333.';
const HAT_COLORS = { 1: '#3c8fe0', 2: '#2c74c4', 3: '#f4fbff' } as const;
export const hatRows = (big: boolean): string[] => rows(big ? HAT_BIG : HAT_SMALL);

const hats = new Map<boolean, { fill: string; d: string }[]>();
/** Bere (ve büyükte atkı): renk başına bir yol, Zody'nin 100×100 alanında. */
export function hatPaths(big: boolean): { fill: string; d: string }[] {
  let hit = hats.get(big);
  if (!hit) {
    const map = hatRows(big);
    const c = 100 / map[0]!.length;
    hit = Object.entries(HAT_COLORS).map(([on, fill]) => ({ fill, d: cells(map, c, on, 0, -c, big ? 0.86 : 0.9) }));
    hats.set(big, hit);
  }
  return hit;
}

const MARKS: Partial<Record<ZodyMood, PixelIcon>> = { attention: 'bang', done: 'star', music: 'note', sleep: 'zz' };
const marks = new Map<ZodyMood, string | null>();
/** Sağ üstteki işaret (ünlem, yıldız, nota, z); olmayan hâlde null. */
export function markPath(mood: ZodyMood): string | null {
  if (!marks.has(mood)) marks.set(mood, MARKS[mood] ? cells(iconRows(MARKS[mood]), 3.4, '#', 82, -12, 0.88) : null);
  return marks.get(mood)!;
}

// ---- Rakamlar: 3×5 kare ----

const DIGITS: Record<string, string> = {
  0: '### #.# #.# #.# ###',
  1: '.#. ##. .#. .#. ###',
  2: '### ..# ### #.. ###',
  3: '### ..# ### ..# ###',
  4: '#.# #.# ### ..# ..#',
  5: '### #.. ### ..# ###',
  6: '### #.. ### #.# ###',
  7: '### ..# ..# ..# ..#',
  8: '### #.# ### #.# ###',
  9: '### #.# ### ..# ###',
  ':': '. # . # .',
};
/** Yüzde, derece ve eksi: yalnız isteyen yerde (Başlat menüsü); adada böyle yazılar bugünkü gibi kalır. */
const SIGNS: Record<string, string> = {
  '%': '##..# ##.#. ..#.. .#.## #..##',
  '°': '## ## .. .. ..',
  '-': '... ... ### ... ...',
};
export const signRows = (ch: string): string[] | null => (ch in SIGNS ? rows(SIGNS[ch]!) : null);
export const digitRows = (ch: string): string[] | null => (ch in DIGITS ? rows(DIGITS[ch]!) : null);

/** Yazının kare genişliği ve yolu; rakam ve iki nokta dışında bir şey varsa null. */
export function digits(text: string, fill = 0.86, signs = false): { w: number; d: string } | null {
  if (!text) return null;
  let x = 0;
  let d = '';
  for (const ch of text) {
    const map = digitRows(ch) ?? (signs ? signRows(ch) : null);
    if (!map) return null;
    d += cells(map, 1, '#', x, 0, fill);
    x += map[0]!.length + 1;
  }
  return { w: x - 1, d };
}

/** Piksel rakam için öznitelikler: yazı DOM'da kalır (ekran okuyucu), kareler CSS maskesiyle çizilir (styles/pixel.css
 *  `[data-led]`). Tema Piksel değilse ya da yazı rakam değilse boş: öğe bugünkü gibi görünür. */
export function led(on: boolean, text: string, fill?: number, signs = false): { 'data-led'?: string; style?: string } {
  const hit = on ? digits(text, fill, signs) : null;
  if (!hit) return {};
  const svg = `<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 ${hit.w} 5'><path d='${hit.d}'/></svg>`;
  return { 'data-led': '', style: `--lw:${hit.w};--led:url("data:image/svg+xml,${encodeURIComponent(svg)}")` };
}
