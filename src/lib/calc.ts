// Arama çubuğu hesabı (F6). Saf, `eval`/`Function` yok: elle yazılmış özyinelemeli ayrıştırıcı.
//
// Yazım: sayılar, + - * / × ÷ x ^ %, parantez, √, tekli eksi. Ondalık ayırıcı virgül olan dillerde metinde virgül
// varsa odur (noktalar binlik sayılır: "1.250,5"), yoksa nokta ("15.5"). Nokta olan dillerde (İngilizce, Japonca,
// Korece, Çince) virgül binliktir ("1,250.5"); üç haneyi ayırmıyorsa ondalık sayılır ("3,5").
// Yüzde: tek başına "%50" → 0,5; "200 + %10" ya da "200 + 10%" → 220 (hesap makinesi gibi); "200 * 15%" → 30.
// Hesap sayılmayanlar null döner: tek sayı ("2026"), işlemsiz metin, sıfıra bölme, taşan ya da sonsuz sonuç.

import { locale } from './i18n';

/** Dilin sayı yazımı. */
export function numbersOf(tag: string): { decimal: string; group: string } {
  // Beş hane: İspanyolca ve Lehçe dört haneli sayıyı ayırmaz.
  const parts = new Intl.NumberFormat(tag).formatToParts(12345.6);
  return { decimal: parts.find(p => p.type === 'decimal')!.value, group: parts.find(p => p.type === 'group')!.value };
}

const MAX_LEN = 200;
const MAX_DEPTH = 32;

type Tok = { t: 'num'; v: number } | { t: 'op'; v: string };

/** Tek sayının metni → JavaScript yazımı. */
function plain(text: string, comma: boolean, dot: boolean): string {
  if (dot) return /^\d{1,3}(,\d{3})+(\.\d*)?$/.test(text) ? text.replace(/,/g, '') : text.includes('.') ? text : text.replace(',', '.');
  return comma ? text.replace(/\./g, '').replace(',', '.') : text;
}

function tokenize(raw: string, tag: string): Tok[] | null {
  const { decimal, group } = numbersOf(tag);
  // Tam genişlikte yazılan işaretler (Japonca, Çince klavye) düz olur; boşlukla ayrılan binlikler (Fransızca, Lehçe, Rusça) birleşir.
  let input = raw.replace(/[\uff01-\uff5e]/g, c => String.fromCharCode(c.charCodeAt(0) - 0xfee0));
  if (/\s/.test(group)) input = input.replace(/(?<=\d)[ \u00a0\u202f](?=\d{3}(?!\d))/g, '');
  const comma = input.includes(',');
  const out: Tok[] = [];
  let i = 0;
  while (i < input.length) {
    const c = input[i] ?? '';
    if (c === ' ' || c === ' ') {
      i++;
      continue;
    }
    if ((c >= '0' && c <= '9') || c === '.' || c === ',') {
      let j = i;
      while (j < input.length && /[0-9.,]/.test(input[j] ?? '')) j++;
      const text = plain(input.slice(i, j), comma, decimal === '.');
      if (!/^(\d+\.?\d*|\.\d+)$/.test(text)) return null;
      out.push({ t: 'num', v: Number(text) });
      i = j;
      continue;
    }
    const op = ({ '×': '*', x: '*', X: '*', '÷': '/', ':': '/', '−': '-', '√': 'r' } as Record<string, string>)[c] ?? c;
    if (!'+-*/^%()r'.includes(op)) return null;
    out.push({ t: 'op', v: op });
    i++;
  }
  return out;
}

class Parser {
  private i = 0;
  private depth = 0;
  constructor(private readonly toks: Tok[]) {}

  private peek(): Tok | undefined {
    return this.toks[this.i];
  }
  private isOp(v: string): boolean {
    const t = this.peek();
    return t?.t === 'op' && t.v === v;
  }

  parse(): number | null {
    const v = this.expr();
    return v !== null && this.i === this.toks.length ? v : null;
  }

  private expr(): number | null {
    if (++this.depth > MAX_DEPTH) return null;
    let left = this.term();
    while (left !== null && (this.isOp('+') || this.isOp('-'))) {
      const op = (this.toks[this.i++] as { v: string }).v;
      const right = this.termOrPercent();
      if (right === null) return null;
      const r = right.percent ? (left * right.v) / 100 : right.v;
      left = op === '+' ? left + r : left - r;
    }
    this.depth--;
    return left;
  }

  /** Toplama/çıkarmanın sağı: yalnız "10%" ya da "%10" ise soldakinin yüzdesi. */
  private termOrPercent(): { v: number; percent: boolean } | null {
    const start = this.i;
    if (this.isOp('%')) {
      this.i++;
      const n = this.peek();
      if (n?.t === 'num') {
        this.i++;
        if (this.endOfTerm()) return { v: n.v, percent: true };
      }
      this.i = start;
    } else {
      const n = this.peek();
      if (n?.t === 'num' && this.toks[this.i + 1]?.t === 'op' && (this.toks[this.i + 1] as { v: string }).v === '%') {
        this.i += 2;
        if (this.endOfTerm()) return { v: n.v, percent: true };
        this.i = start;
      }
    }
    const v = this.term();
    return v === null ? null : { v, percent: false };
  }

  private endOfTerm(): boolean {
    const t = this.peek();
    return !t || (t.t === 'op' && (t.v === '+' || t.v === '-' || t.v === ')'));
  }

  private term(): number | null {
    let left = this.power();
    while (left !== null && (this.isOp('*') || this.isOp('/'))) {
      const op = (this.toks[this.i++] as { v: string }).v;
      const right = this.power();
      if (right === null) return null;
      if (op === '/' && right === 0) return null;
      left = op === '*' ? left * right : left / right;
    }
    return left;
  }

  private power(): number | null {
    const base = this.unary();
    if (base === null || !this.isOp('^')) return base;
    this.i++;
    // Sağdan birleşir: 2^3^2 = 2^9.
    const exp = this.power();
    return exp === null ? null : Math.pow(base, exp);
  }

  private unary(): number | null {
    if (this.isOp('-')) {
      this.i++;
      const v = this.unary();
      return v === null ? null : -v;
    }
    if (this.isOp('+')) {
      this.i++;
      return this.unary();
    }
    if (this.isOp('r')) {
      this.i++;
      const v = this.unary();
      return v === null || v < 0 ? null : Math.sqrt(v);
    }
    if (this.isOp('%')) {
      this.i++;
      const v = this.postfix();
      return v === null ? null : v / 100;
    }
    return this.postfix();
  }

  private postfix(): number | null {
    let v = this.primary();
    while (v !== null && this.isOp('%')) {
      this.i++;
      v = v / 100;
    }
    return v;
  }

  private primary(): number | null {
    const t = this.peek();
    if (!t) return null;
    if (t.t === 'num') {
      this.i++;
      return t.v;
    }
    if (t.v === '(') {
      this.i++;
      const v = this.expr();
      if (v === null || !this.isOp(')')) return null;
      this.i++;
      return v;
    }
    return null;
  }
}

/** Metin bir hesapsa sonucu, değilse null. Sondaki "=" yok sayılır. */
export function calculate(input: string, tag = locale): number | null {
  const text = input.trim().replace(/=\s*$/, '').trim();
  if (!text || text.length > MAX_LEN) return null;
  const toks = tokenize(text, tag);
  if (!toks || toks.length < 2) return null;
  // En az bir işlem gerekir: tek sayı ya da "(5)" hesap değildir.
  if (!toks.some(t => t.t === 'op' && t.v !== '(' && t.v !== ')')) return null;
  const v = new Parser(toks).parse();
  if (v === null || !Number.isFinite(v)) return null;
  return Math.abs(v) < 1e-12 ? 0 : v;
}

/** Ekranda: dilin biçimi, en çok 10 ondalık (Türkçede "1.234,5"). Çok büyük/küçük sayılarda bilimsel gösterim. */
export function formatResult(v: number, tag = locale): string {
  if (Math.abs(v) >= 1e15 || (v !== 0 && Math.abs(v) < 1e-9)) return v.toExponential(6).replace('.', numbersOf(tag).decimal);
  return v.toLocaleString(tag, { maximumFractionDigits: 10 });
}

/** Panoya: binlik ayırıcısız, dilin ondalık işaretiyle ("1234,5"). */
export function copyText(v: number, tag = locale): string {
  const { decimal, group } = numbersOf(tag);
  return formatResult(v, tag).split(decimal).map(p => p.replaceAll(group, '')).join(decimal);
}
