// Taşma denemesinin sahte çevirileri: çeviri bitmeden "metin uzun olsa ne olur" sorusuna bakmak için. Uygulamaya girmez.
// Uzunluk payı arayüz çevirilerinin alışılmış artışıdır: kısa sözde fazla (Kapat → Schließen), uzun cümlede üçte bir.

const SYL = {
  de: 'schlie ßen ein stel lun gen ver bin dun gen über prü fen aus wäh len be nach rich ti gung zu rück set zen öff nen spei chern an zei gen'.split(' '),
  ru: 'на строй ки под клю че ние уве дом ле ни я со хра нить от крыть за крыть вы брать про дол жить об щий ра бо та щё жду шир'.split(' '),
  ja: [...'設定通知開閉保存接続確認選択続行表示変更アプリケーションファイルを追加しますのでになる時間音楽画面'],
  ko: [...'설정알림열기닫기저장연결확인선택계속표시변경앱파일추가합니다시간음악화면작업완료'],
  zh: [...'设置通知打开关闭保存连接确认选择继续显示更改应用文件添加时间音乐屏幕任务完成'],
};
export const FAKE = Object.keys(SYL);

const seed = s => [...s].reduce((h, c) => (h * 31 + c.codePointAt(0)) >>> 0, 7);
const target = {
  long: n => (n <= 3 ? n + 3 : n <= 12 ? n + 4 : n <= 30 ? Math.round(n * 1.38) : Math.round(n * 1.3)),
  ja: n => Math.max(2, Math.round(n * 0.6)),
  ko: n => Math.max(2, Math.round(n * 0.55)),
  zh: n => Math.max(2, Math.round(n * 0.42)),
};

/** Takvim başlıkları her dilde kısadır (Mo, Пн, 月). */
const DAYS = /^(P[tzea]|Sa|Ça|C[ut]|Pzt|Sal|Çar|Per|Cum|Cmt|Paz)$/;
const DAY = { de: 'Mo.', ru: 'Пн.', ja: '月', ko: '월', zh: '周一' };

/** Bir metin parçası (yer tutucular arasındaki). Baştaki ve sondaki boşluk ile noktalama yerinde kalır. */
function piece(text, lang) {
  const m = /^([^\p{L}]*)([\s\S]*?)([^\p{L}]*)$/u.exec(text);
  const core = m[2];
  if (!core) return text;
  if (DAYS.test(core)) return m[1] + DAY[lang] + m[3];
  const syl = SYL[lang];
  let r = seed(core);
  const next = k => ((r = (Math.imul(r, 1103515245) + 12345) >>> 0) >>> 12) % k;
  // Kısaltma ve birim (dk, sn, GB, CPU) uzamaz.
  if (/^(\p{Lu}{2,4}|\p{Ll}{1,2})$/u.test(core)) return lang === 'ru' ? m[1] + (core.length > 1 ? 'мин' : 'ч') + m[3] : lang === 'de' ? text : m[1] + syl[next(syl.length)] + m[3];
  if (lang === 'de' || lang === 'ru') {
    const want = target.long(core.length);
    // Almancanın birleşik kelimeleri: 22 harfe kadar tek kelime.
    let out = '';
    let word = 0;
    let max = 7 + next(14);
    while (out.length < want) {
      if (word >= max && want - out.length > 4) {
        out += ' ';
        word = 0;
        max = 5 + next(16);
      }
      const s = syl[next(syl.length)];
      out += s;
      word += s.length;
    }
    if (/^\p{Lu}/u.test(core)) out = out[0].toLocaleUpperCase(lang) + out.slice(1);
    return m[1] + out + m[3];
  }
  const want = target[lang](core.length);
  let out = '';
  for (let i = 0; i < want; i++) out += lang === 'ko' && i % 5 === 4 && i < want - 1 ? ` ${syl[next(syl.length)]}` : syl[next(syl.length)];
  return m[1] + out + m[3];
}

export const fake = (key, lang) => key.split('@@')[0].split(/(\{\d\}|\n)/).map(p => (/^\{\d\}$|^\n$/.test(p) ? p : piece(p, lang))).join('');
