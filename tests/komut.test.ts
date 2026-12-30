import { describe, expect, it, vi } from 'vitest';
import { computerTaskHint } from '../src/lib/commands';
import { LANGS } from '../src/lib/i18n';
import { guessRepo, matchJob, wantsAllRepos } from '../src/lib/job-match';
import type { Grammar, Intent } from '../src/lib/komut/tur';
import en, { findDate, findTime, minutesIn, normalize } from '../src/lib/komut/en';
import { matchSave, matchSaved, parseWhen, type SavedJob } from '../src/lib/small-jobs';

const files = import.meta.glob<Grammar>('../src/lib/komut/??.ts', { import: 'default', eager: true });
const all = Object.fromEntries(Object.values(files).map(g => [g.id, g])) as Record<string, Grammar>;

// 22 Ekim 2026 Perşembe, 09:00
const NOW = new Date(2026, 9, 22, 9, 0);
/** Niyet tek satır: "volume set 40", "todo Buy milk #home". */
function line(i: Intent): string {
  const { kind, ...rest } = i as { kind: string } & Record<string, unknown>;
  return [kind, ...Object.entries(rest).map(([k, v]) => (k === 'tag' ? `#${v}` : String(v)))].join(' ');
}
const check = (g: Grammar, cases: Record<string, string[]>) => {
  const wrong: string[] = [];
  for (const [want, says] of Object.entries(cases))
    for (const say of says) {
      const got = line(g.parse(say, NOW));
      if (got !== want) wrong.push(`${say} → ${got} (beklenen: ${want})`);
    }
  expect(wrong).toEqual([]);
};

describe('dil dosyaları', () => {
  it('her dilin komut dosyası var ve kimliği dosya adıyla aynı', () => {
    for (const [file, g] of Object.entries(files)) expect(file).toContain(`/${g.id}.ts`);
    expect(Object.keys(all).sort()).toEqual(LANGS.map(l => l.id).sort());
  });
  it('gösterilen her örnek cümle anlaşılıyor', () => {
    for (const g of Object.values(all)) {
      expect(g.examples).toHaveLength(6);
      for (const e of g.examples) expect(g.parse(e, NOW).kind, `${g.id}: ${e}`).not.toBe('unknown');
    }
  });
  it('fork, issue ve PR cümlesi her dilde işe gider, komut sanılmaz', () => {
    const says: Record<string, string> = {
      tr: 'forkları incele', en: 'review my forks', de: 'analysiere meine Forks', fr: 'analyse mes forks', es: 'revisa mis forks', pt: 'analisar meus forks',
      it: 'analizza i miei fork', pl: 'przejrzyj moje forki', ru: 'проверь мои форки', ja: 'フォークを確認して', ko: '포크 검토해줘', zh: '检查我的fork',
    };
    for (const [id, say] of Object.entries(says)) {
      expect(all[id]!.parse(say, NOW).kind, say).toBe('unknown');
      expect(matchJob(say, all[id])?.template, say).toBe('forks');
    }
  });
});

describe('arayüzde önerilen cümleler', () => {
  const NB = '\u00a0';
  it('Almanca', () => {
    check(all.de!, {
      'timer 25': ['25 Minuten Timer'], 'timer 10': ['10 min Timer'], 'music pause': ['Musik pausieren'], 'volume down': ['Leiser'],
      'ask agents': ['Was macht Claude gerade?'], 'ask today': ['Was steht heute an?'], 'todo Milch kaufen': ['Setz Milch kaufen auf die To-do-Liste'],
    });
    expect(matchJob('Analysiere meine Forks', all.de)?.template).toBe('forks');
    expect(matchJob('Erstelle einen Projektstatus', all.de)?.template).toBe('report');
    expect(matchSaved('Starte Test', [{ name: 'Test' } as SavedJob], all.de)?.name).toBe('Test');
  });
  it('Fransızca', () => {
    check(all.fr!, {
      'timer 25': ['Minuteur de 25 minutes'], 'timer 10': ['Minuteur 10 min'], 'music pause': ['Mets la musique en pause'], 'volume down': ['Baisse le son'],
      'ask agents': ['Que fait Claude ?', `Que fait Claude${NB}?`], 'ask today': [`Qu'est-ce qu'il y a aujourd'hui${NB}?`],
      'todo Acheter du lait': ['Ajoute acheter du lait à ma liste de tâches'],
    });
    expect(matchJob('Analyse mes forks', all.fr)?.template).toBe('forks');
    expect(matchJob("Prépare un rapport d'état", all.fr)?.template, '"prépare" PR sanılmaz').toBe('report');
    expect(matchSaved('Lance Test', [{ name: 'Test' } as SavedJob], all.fr)?.name).toBe('Test');
  });
});

describe('İngilizce', () => {
  it('zamanlayıcı ve odak', () =>
    check(en, {
      'timer 25': ['25 minute timer', 'Set a timer for 25 minutes', 'start a 25-minute timer', 'timer 25 min', 'set a twenty-five minute timer please', '25 min timer'],
      'timer 30': ['half an hour timer', 'set a timer for half an hour'],
      'timer 90': ['timer for an hour and a half', 'set a timer for 1.5 hours', 'one and a half hour timer', 'timer 1h 30m'],
      'timer 60': ['set a timer for an hour'],
      'timer 10': ['count down 10 minutes', 'remind me in 10 minutes', '10 min timer', 'start 10 minutes'],
      'timerOp pause': ['pause the timer', 'stop the timer'],
      'timerOp reset': ['reset the timer', 'cancel my timer'],
      'timerOp start': ['resume the timer', 'start the timer'],
      'ask timer': ['how much time is left', 'how much time is left on the timer?', 'time left', 'timer'],
      'focus true': ['start focus mode', 'pomodoro', 'start a pomodoro'],
      'focus false': ['stop focus', 'end the pomodoro'],
      unknown: ['set an alarm for 7am'],
    }));
  it('müzik ve ses düzeyi', () =>
    check(en, {
      'music pause': ['Pause the music', 'stop the music', 'turn off the music'],
      'music play': ['play music', 'resume the song', 'play some music', 'turn on the music'],
      'music next': ['next song', 'skip', 'next', 'skip this song'],
      'music prev': ['previous track', 'go back'],
      'ask music': ["what's playing?", 'what song is this', "what's this song"],
      'volume down': ['Turn the volume down', 'turn it down', 'quieter', 'volume down', 'turn the music down', 'lower the volume', 'decrease the volume by 10'],
      'volume up': ['louder', 'turn up the volume', 'turn it up', 'raise the volume', 'turn up the music'],
      'volume set 40': ['set the volume to 40%', 'volume 40', 'volume to 40 percent', 'turn the volume up to 40'],
      'volume mute': ['mute', 'mute the sound', 'turn off the sound'],
      'volume unmute': ['unmute', 'turn the sound back on'],
      pause: ['stop', 'pause'],
      resume: ['continue', 'resume'],
    }));
  it('takvim', () =>
    check(en, {
      'event Meeting 2026-10-23 10:00': ['Add a meeting tomorrow at 10', 'schedule a meeting tomorrow at 10am', 'add meeting to my calendar tomorrow at ten', 'Can you add a meeting for tomorrow at 10:00?'],
      'event Lunch with Anna 2026-10-23 13:00': ['add lunch with Anna tomorrow at 1pm', 'put lunch with Anna on my calendar for tomorrow at 1 p.m.'],
      'event Dentist 2026-11-03 null': ['add dentist on November 3rd', 'add dentist to calendar 3 November', 'add dentist on 3/11'],
      'event Cinema 2026-10-23 19:00': ['add cinema on Friday at 7 in the evening', 'add cinema friday 7pm', 'add cinema fri at 7'],
      'event Call mom 2026-10-23 17:00': ['remind me to call mom tomorrow at 5'],
      'event Presentation 2026-10-29 14:30': ['schedule presentation next thursday at 14:30', 'add a presentation on thursday at half past 2'],
      'event Event 2026-10-23 10:00': ['add an event tomorrow at 10'],
    }));
  it('yapılacaklar', () =>
    check(en, {
      'todo Buy milk': ['add buy milk to my to-do list', 'Add buy milk to my to-dos', 'todo: buy milk', 'add a task: buy milk', 'new task buy milk', 'remind me to buy milk', 'put buy milk on my list', 'add to my to-do list: buy milk'],
      'todo Call Anna about the README': ['add call Anna about the README to my tasks'],
      'todo Fix tests #Zodyvels': ['add fix tests to my to-dos for the Zodyvels project', 'add fix tests #Zodyvels to my to-do list'],
      'todo Play the new song': ['add play the new song to my to-do list'],
      'ask todos': ["what's on my to-do list", 'show my tasks', 'how many todos do I have'],
    }));
  it('sorular, sistem ve sohbet', () =>
    check(en, {
      'ask today': ["What's on today?", 'what do I have today', "what's my schedule", 'any meetings today?', 'what is today'],
      'ask tomorrow': ["what's on tomorrow", 'do I have anything tomorrow?'],
      'ask agents': ['What is Claude doing?', "what's claude doing", 'is codex done', 'how are the agents doing', 'agent status'],
      'ask approvals': ['any pending approvals', 'are there approvals waiting'],
      'ask battery': ['how much battery do I have', 'battery'],
      'ask time': ['what time is it', "what's the time"],
      'ask date': ["what's the date", 'what day is it'],
      'dark true': ['dark mode', 'switch to dark theme', 'turn on dark mode'],
      'dark false': ['light mode', 'turn off dark mode'],
      'radio wifi false': ['turn off wifi', 'turn wi-fi off'],
      'radio bluetooth true': ['turn on bluetooth'],
      'page bluetooth': ['open bluetooth settings'],
      'open settings': ['open settings', 'settings'],
      'open taskManager': ['open task manager'],
      'open dataFolder': ['open the data folder'],
      'talk approve': ['yes', 'approve', 'approve it', 'ok allow it', 'confirm'],
      'talk hello': ['hi', 'hey zody', 'zody', 'good morning'],
      'talk thanks': ['thanks', 'thank you so much'],
      'talk help': ['help', 'what can you do?'],
      'talk who': ['who are you?'],
      'talk mood': ['how are you?'],
      unknown: ['write me a poem', 'who won the game', 'what is the capital of France', 'turn my essay into bullet points', 'job: plan the week', 'summarize new issues', 'the next step in our plan', 'tell me about Claude Monet and how he painted while working in his garden at Giverny'],
    }));
  it('tarih, saat ve süre okuma', () => {
    const date = (t: string) => findDate(normalize(t).toLowerCase(), NOW)?.value;
    expect([date('day after tomorrow'), date('in 3 days'), date('monday'), date('December 25th'), date('10/25'), date('on the 5th'), date('31 february')]).toEqual(['2026-10-24', '2026-10-25', '2026-10-26', '2026-12-25', '2026-10-25', '2026-11-05', undefined]);
    const time = (t: string) => findTime(normalize(t).toLowerCase())?.value;
    expect([time('at 3'), time('9 in the morning at 9'), time('noon'), time('12am'), time('quarter to 5'), time('tonight at 8'), time('10.30 am'), time('at 25 minutes'), time('two clients')]).toEqual(['15:00', '09:00', '12:00', '00:00', '16:45', '20:00', '10:30', undefined, undefined]);
    expect(minutesIn(normalize('1 hour 15 minutes'))).toBe(75);
  });
  it('işler: tanıma, kaydetme, adıyla çağırma', () => {
    const t = (s: string) => matchJob(s, en)?.template ?? null;
    expect([t('review the forks of acme/app'), t('summarize new issues'), t('look at open PRs'), t('give me a project status report'), t('job: plan the week'), t('research Tauri 3'), t('write an email')]).toEqual(['forks', 'issues', 'pulls', 'report', 'free', 'free', null]);
    expect(matchJob('review the forks of acme/app', en)?.repo).toBe('acme/app');
    expect(guessRepo('check acme/app', [])).toBe('acme/app');
    expect(wantsAllRepos('review forks in all my repos', en)).toBe(true);
    expect(parseWhen('every Monday', en)).toEqual({ days: 1, hour: 9, minute: 0 });
    expect(parseWhen('every Sunday evening', en)).toEqual({ days: 64, hour: 18, minute: 0 });
    expect(parseWhen('weekdays at 8:30', en)).toEqual({ days: 0x1f, hour: 8, minute: 30 });
    expect(parseWhen('every friday at 6pm', en)).toEqual({ days: 16, hour: 18, minute: 0 });
    expect(parseWhen('every day at 7', en)).toEqual({ days: 0x7f, hour: 7, minute: 0 });
    expect(parseWhen('every day at 25', en)).toBeNull();
    expect(matchSave('do this every Monday', en)).toEqual({ when: { days: 1, hour: 9, minute: 0 }, name: null });
    expect(matchSave('save this as "Friday report"', en)).toEqual({ when: null, name: 'Friday report' });
    expect(matchSave('save this as morning summary every day', en)).toEqual({ when: { days: 0x7f, hour: 9, minute: 0 }, name: 'morning summary' });
    expect([matchSave('save this to my to-do list', en), matchSave('exercise every monday', en)]).toEqual([null, null]);
    const saved = [{ id: 1, name: 'Weekly report' }] as SavedJob[];
    expect(matchSaved('run the weekly report', saved, en)?.id).toBe(1);
    expect(matchSaved('what is the weekly report', saved, en)).toBeNull();
  });
  it('arayüzün "şöyle de" diye önerdiği cümleler anlaşılır', () => {
    check(en, {
      'timer 10': ['10 min timer'],
      'timer 25': ['25 minute timer', '25 min timer'],
      'todo Buy milk': ['Add buy milk to my to-dos'],
      'ask today': ["What's on today?"],
      'ask agents': ['What is Claude doing?', "What's Claude doing?"],
      'music pause': ['stop the music', 'pause the music'],
      'event Meeting 2026-10-23 10:00': ['add meeting tomorrow at 10', 'add a meeting tomorrow at 10'],
    });
    for (const s of ['do this every Friday', 'do this every Monday', 'save this']) expect(matchSave(s, en), s).not.toBeNull();
    expect(parseWhen('do this every Friday', en)?.days).toBe(16);
    for (const s of ['scan my forks', 'review my forks']) expect([en.parse(s, NOW).kind, matchJob(s, en)?.template], s).toEqual(['unknown', 'forks']);
    expect(matchJob('prepare a project status report', en)?.template).toBe('report');
    // Kayıtlı işin adında komut sözü geçse de iş çalışır, komut sanılmaz.
    for (const name of ['Weekly report', 'Daily fork analysis', 'Music timer cleanup', "Today's plan"]) {
      const say = `run ${name}`;
      expect([en.parse(say, NOW).kind, matchSaved(say, [{ id: 1, name }] as SavedJob[], en)?.id], say).toEqual(['unknown', 1]);
    }
  });
  it('bilgisayar kullanma önerisi', () => {
    for (const s of ['open YouTube and play lofi', 'click the blue button', 'use my computer to fill this in']) expect(computerTaskHint(s, en), s).toBe(true);
    for (const s of ['what time is it', 'pause the music', 'add a meeting tomorrow']) expect(computerTaskHint(s, en), s).toBe(false);
  });
});

// Çekirdek diller: her niyet için o dilde birkaç doğal cümle.
const CORE: Record<string, Record<string, string[]>> = {
  de: {
    'timer 25': ['Stell einen Timer auf 25 Minuten', '25-Minuten-Timer', 'Timer fünfundzwanzig Minuten'],
    'timer 30': ['Timer für eine halbe Stunde'],
    'timer 90': ['Timer 1,5 Stunden'],
    'timer 60': ['Stell einen Timer auf eine Stunde'],
    'timerOp pause': ['Timer pausieren', 'Stopp den Timer'],
    'timerOp reset': ['Timer zurücksetzen', 'Timer aus'],
    'timerOp start': ['Timer fortsetzen'],
    'ask timer': ['Wie viel Zeit ist noch übrig?', 'Wie lange noch?'],
    'focus true': ['Pomodoro starten'],
    'focus false': ['Fokus beenden'],
    'music pause': ['Musik stoppen', 'Musik aus', 'Stopp die Musik bitte'],
    'music play': ['Spiel Musik', 'Musik weiter', 'Musik an'],
    'music next': ['Nächstes Lied', 'nächster', 'Song überspringen'],
    'music prev': ['Vorheriges Lied'],
    'ask music': ['Was läuft gerade?', 'Welches Lied ist das?'],
    'volume up': ['Lauter', 'Mach die Musik lauter', 'Lautstärke erhöhen', '10 lauter'],
    'volume down': ['Leiser bitte', 'Lautstärke verringern'],
    'volume set 40': ['Lautstärke auf 40 %', 'Lautstärke 40', 'Erhöhe die Lautstärke auf 40'],
    'volume mute': ['Stummschalten', 'Ton aus'],
    'volume unmute': ['Stummschaltung aufheben', 'Ton an'],
    'todo Milch kaufen': ['Setz Milch kaufen auf die To-do-Liste', 'Füge Milch kaufen zu meinen Aufgaben hinzu', 'Todo: Milch kaufen', 'Neue Aufgabe: Milch kaufen', 'Milch kaufen auf die Liste setzen'],
    'ask todos': ['Was steht auf meiner To-do-Liste?', 'Zeig meine Aufgaben'],
    'ask time': ['Wie spät ist es?', 'Wie viel Uhr ist es?'],
    'ask date': ['Welcher Tag ist heute?'],
    'ask battery': ['Wie voll ist der Akku?'],
    'ask today': ['Was steht heute an?', 'Was habe ich heute?'],
    'ask tomorrow': ['Was steht morgen an?'],
    'ask agents': ['Was macht Claude gerade?', 'Ist Codex fertig?'],
    'talk hello': ['Hallo Zody', 'Guten Morgen'],
    'talk thanks': ['Danke!'],
    'talk help': ['Hilfe', 'Was kannst du?'],
    'talk approve': ['Ja', 'Genehmigen'],
    pause: ['Stopp', 'Pause'],
    resume: ['Weiter'],
    unknown: ['Schreib mir ein Gedicht', 'Nächste Woche fahre ich weg', 'Wer hat gestern gewonnen?', 'Schreib mir bitte einen Text über die Musik im alten Wien und spiel mit Worten'],
  },
  fr: {
    'timer 25': ['Minuteur de 25 minutes', 'Mets un minuteur de vingt-cinq minutes', 'Lance un timer 25 min'],
    'timer 30': ["Minuteur d'une demi-heure"],
    'timer 90': ['Minuteur 1 heure et demie'],
    'timer 60': ["Mets un minuteur d'une heure"],
    'timerOp pause': ['Mets le minuteur en pause'],
    'timerOp reset': ['Annule le minuteur', 'Réinitialise le minuteur'],
    'timerOp start': ['Reprends le minuteur'],
    'ask timer': ['Combien de temps reste-t-il ?', 'Il reste combien ?'],
    'focus true': ['Lance un pomodoro'],
    'focus false': ['Arrête le pomodoro'],
    'music pause': ['Mets la musique en pause', 'Arrête la musique', 'Coupe la musique'],
    'music play': ['Joue de la musique', 'Reprends la musique', 'Mets de la musique'],
    'music next': ['Chanson suivante', 'suivant', 'Passe cette chanson'],
    'music prev': ['Chanson précédente'],
    'ask music': ["C'est quoi cette chanson ?", 'Quelle est cette chanson ?'],
    'volume up': ['Plus fort', 'Augmente le volume', 'Monte le son'],
    'volume down': ['Moins fort', 'Baisse le son', 'Baisse le volume'],
    'volume set 40': ['Mets le volume à 40 %', 'Volume 40', 'Baisse le volume à 40'],
    'volume mute': ['Coupe le son', 'Muet'],
    'volume unmute': ['Remets le son', 'Désactive la sourdine'],
    'todo Acheter du lait': ['Ajoute acheter du lait à ma liste de tâches', 'Ajoute acheter du lait aux tâches', 'Todo : acheter du lait', 'Nouvelle tâche : acheter du lait', 'Ajoute à ma liste : acheter du lait'],
    'ask todos': ['Quelles sont mes tâches ?', 'Montre mes tâches'],
    'ask time': ['Quelle heure est-il ?'],
    'ask date': ['Quel jour sommes-nous ?', 'On est le combien ?'],
    'ask battery': ['Niveau de batterie'],
    'ask today': ["Qu'est-ce qu'il y a aujourd'hui ?", "Qu'ai-je de prévu aujourd'hui ?"],
    'ask tomorrow': ["Qu'est-ce que j'ai demain ?"],
    'ask agents': ['Que fait Claude ?', 'Codex a fini ?'],
    'talk hello': ['Bonjour', 'Salut Zody'],
    'talk thanks': ['Merci beaucoup'],
    'talk help': ['Aide', 'Que peux-tu faire ?'],
    'talk approve': ['Oui', 'Approuver'],
    pause: ['Pause', 'Stop'],
    resume: ['Continue'],
    unknown: ['Écris-moi un poème', 'Quel est son nom ?', 'La semaine prochaine je pars'],
  },
  es: {
    'timer 25': ['Temporizador de 25 minutos', 'Pon un temporizador de veinticinco minutos', 'Pon 25 min'],
    'timer 30': ['Temporizador de media hora'],
    'timer 90': ['Temporizador de una hora y media'],
    'timer 60': ['Pon un temporizador de una hora'],
    'timerOp pause': ['Pausa el temporizador', 'Para el temporizador'],
    'timerOp reset': ['Cancela el temporizador', 'Reinicia el temporizador'],
    'timerOp start': ['Reanuda el temporizador'],
    'ask timer': ['¿Cuánto tiempo queda?', '¿Cuánto falta?'],
    'focus true': ['Inicia un pomodoro'],
    'focus false': ['Termina el pomodoro'],
    'music pause': ['Pausa la música', 'Para la música', 'Quita la música'],
    'music play': ['Pon música', 'Reproduce música', 'Continúa la canción'],
    'music next': ['Siguiente canción', 'siguiente', 'Salta esta canción'],
    'music prev': ['Canción anterior'],
    'ask music': ['¿Qué canción es esta?', '¿Qué suena?', '¿Qué está sonando?'],
    'volume up': ['Más alto', 'Sube el volumen', 'Más fuerte'],
    'volume down': ['Baja el volumen', 'Más bajo'],
    'volume set 40': ['Pon el volumen al 40 %', 'Volumen 40', 'Sube el volumen a 40'],
    'volume mute': ['Silencio', 'Silenciar', 'Quita el sonido'],
    'volume unmute': ['Quita el silencio', 'Activa el sonido'],
    'todo Comprar leche': ['Añade comprar leche a mis tareas', 'Agrega comprar leche a la lista de tareas', 'Todo: comprar leche', 'Nueva tarea: comprar leche', 'Añade a mis tareas comprar leche'],
    'ask todos': ['¿Qué tareas tengo?', 'Muestra mis tareas'],
    'ask time': ['¿Qué hora es?'],
    'ask date': ['¿Qué día es hoy?'],
    'ask battery': ['¿Cuánta batería tengo?'],
    'ask today': ['¿Qué hay hoy?', '¿Qué tengo hoy?'],
    'ask tomorrow': ['¿Qué tengo mañana?'],
    'ask agents': ['¿Qué hace Claude?', '¿Codex ha terminado?'],
    'talk hello': ['Hola Zody', 'Buenos días'],
    'talk thanks': ['Gracias'],
    'talk help': ['Ayuda', '¿Qué puedes hacer?'],
    'talk approve': ['Sí', 'Aprobar'],
    pause: ['Pausa', 'Para'],
    resume: ['Continúa', 'Sigue'],
    unknown: ['Escribe un poema', '¿Quién ganó ayer?', 'La próxima semana viajo'],
  },
  pt: {
    'timer 25': ['Timer de 25 minutos', 'Coloque um timer de vinte e cinco minutos', 'Inicie 25 min'],
    'timer 30': ['Timer de meia hora'],
    'timer 90': ['Timer de uma hora e meia'],
    'timer 60': ['Coloca um timer de uma hora'],
    'timerOp pause': ['Pausar o timer', 'Pare o timer'],
    'timerOp reset': ['Cancelar o timer', 'Zerar o timer'],
    'timerOp start': ['Continuar o timer'],
    'ask timer': ['Quanto tempo falta?', 'Quanto falta?'],
    'focus true': ['Iniciar pomodoro'],
    'focus false': ['Encerrar o foco'],
    'music pause': ['Pausar a música', 'Para a música', 'Desliga a música'],
    'music play': ['Tocar música', 'Toca uma música', 'Continuar a música'],
    'music next': ['Próxima música', 'próxima', 'Pular esta música'],
    'music prev': ['Música anterior'],
    'ask music': ['Que música é essa?', 'O que está tocando?'],
    'volume up': ['Mais alto', 'Aumentar o volume', 'Aumenta o som'],
    'volume down': ['Abaixar o volume', 'Diminui o som', 'Mais baixo'],
    'volume set 40': ['Volume em 40%', 'Volume 40', 'Aumente o volume para 40'],
    'volume mute': ['Mudo', 'Silenciar', 'Desliga o som'],
    'volume unmute': ['Tirar do mudo', 'Liga o som'],
    'todo Comprar leite': ['Adicionar comprar leite às tarefas', 'Adicione comprar leite à minha lista de tarefas', 'Todo: comprar leite', 'Nova tarefa: comprar leite', 'Adicione às tarefas: comprar leite'],
    'ask todos': ['Quais são minhas tarefas?', 'Mostrar tarefas'],
    'ask time': ['Que horas são?'],
    'ask date': ['Que dia é hoje?'],
    'ask battery': ['Quanto de bateria eu tenho?'],
    'ask today': ['O que tem hoje?', 'O que eu tenho hoje?'],
    'ask tomorrow': ['O que tenho amanhã?'],
    'ask agents': ['O que o Claude está fazendo?', 'O Codex terminou?'],
    'talk hello': ['Oi Zody', 'Bom dia'],
    'talk thanks': ['Obrigado', 'Valeu!'],
    'talk help': ['Ajuda', 'O que você pode fazer?'],
    'talk approve': ['Sim', 'Aprovar'],
    pause: ['Pausar', 'Parar'],
    resume: ['Continuar'],
    unknown: ['Escreva um poema', 'Quem ganhou ontem?', 'Na próxima semana vou viajar'],
  },
  it: {
    'timer 25': ['Timer di 25 minuti', 'Imposta un timer di venticinque minuti', 'Avvia 25 min'],
    'timer 30': ["Timer di mezz'ora"],
    'timer 90': ["Timer di un'ora e mezza"],
    'timer 60': ["Imposta un timer di un'ora"],
    'timerOp pause': ['Metti in pausa il timer', 'Ferma il timer'],
    'timerOp reset': ['Annulla il timer', 'Azzera il timer'],
    'timerOp start': ['Riprendi il timer'],
    'ask timer': ['Quanto tempo manca?', 'Quanto manca?'],
    'focus true': ['Avvia un pomodoro'],
    'focus false': ['Termina il pomodoro'],
    'music pause': ['Metti in pausa la musica', 'Ferma la musica', 'Spegni la musica'],
    'music play': ['Metti la musica', 'Riproduci musica', 'Riprendi la canzone'],
    'music next': ['Prossima canzone', 'avanti', 'Salta questa canzone'],
    'music prev': ['Canzone precedente'],
    'ask music': ['Che canzone è questa?', 'Cosa sta suonando?'],
    'volume up': ['Più forte', 'Alza il volume', 'Più alto'],
    'volume down': ['Abbassa il volume', 'Più piano'],
    'volume set 40': ['Volume al 40%', 'Volume 40', 'Alza il volume a 40'],
    'volume mute': ['Muto', "Disattiva l'audio", 'Silenzia'],
    'volume unmute': ['Disattiva il muto', "Riattiva l'audio"],
    'todo Comprare il latte': ['Aggiungi comprare il latte alle cose da fare', 'Aggiungi comprare il latte alla mia lista', 'Todo: comprare il latte', 'Nuova attività: comprare il latte', 'Aggiungi alla lista: comprare il latte'],
    'ask todos': ['Quali cose da fare ho?', 'Mostra le attività', 'Cosa devo fare?'],
    'ask time': ['Che ore sono?'],
    'ask date': ['Che giorno è oggi?'],
    'ask battery': ['Quanta batteria ho?'],
    'ask today': ["Cosa c'è oggi?", 'Che impegni ho oggi?'],
    'ask tomorrow': ["Cosa c'è domani?"],
    'ask agents': ['Cosa sta facendo Claude?', 'Codex ha finito?'],
    'talk hello': ['Ciao Zody', 'Buongiorno'],
    'talk thanks': ['Grazie mille'],
    'talk help': ['Aiuto', 'Cosa puoi fare?'],
    'talk approve': ['Sì', 'Approva'],
    pause: ['Pausa', 'Fermati'],
    resume: ['Continua', 'Riprendi'],
    unknown: ['Scrivi una poesia', 'Chi ha vinto ieri?', 'La prossima settimana parto'],
  },
  pl: {
    'timer 25': ['Minutnik na 25 minut', 'Ustaw minutnik na dwadzieścia pięć minut', 'Odliczaj 25 min'],
    'timer 30': ['Minutnik na pół godziny'],
    'timer 90': ['Minutnik na półtorej godziny'],
    'timer 60': ['Ustaw minutnik na 1 godzinę'],
    'timerOp pause': ['Zatrzymaj minutnik', 'Wstrzymaj minutnik'],
    'timerOp reset': ['Anuluj minutnik', 'Zresetuj minutnik', 'Wyłącz minutnik'],
    'timerOp start': ['Wznów minutnik'],
    'ask timer': ['Ile czasu zostało?', 'Ile zostało?'],
    'focus true': ['Włącz pomodoro'],
    'focus false': ['Zakończ pomodoro'],
    'music pause': ['Wstrzymaj muzykę', 'Zatrzymaj muzykę', 'Wyłącz muzykę'],
    'music play': ['Włącz muzykę', 'Graj muzykę', 'Wznów piosenkę'],
    'music next': ['Następna piosenka', 'następna', 'Pomiń tę piosenkę'],
    'music prev': ['Poprzednia piosenka'],
    'ask music': ['Co teraz gra?', 'Jaka to piosenka?'],
    'volume up': ['Głośniej', 'Zwiększ głośność', 'Podgłośnij'],
    'volume down': ['Ścisz', 'Ciszej', 'Zmniejsz głośność'],
    'volume set 40': ['Głośność na 40%', 'Głośność 40', 'Zwiększ głośność do 40'],
    'volume mute': ['Wycisz', 'Wyłącz dźwięk'],
    'volume unmute': ['Wyłącz wyciszenie', 'Włącz dźwięk'],
    'todo Kup mleko': ['Dodaj kup mleko do listy zadań', 'Dodaj kup mleko do zadań', 'Todo: kup mleko', 'Nowe zadanie: kup mleko', 'Dopisz do listy: kup mleko'],
    'ask todos': ['Jakie mam zadania?', 'Pokaż zadania'],
    'ask time': ['Która godzina?', 'Która jest godzina?'],
    'ask date': ['Jaki dziś dzień?', 'Jaki jest dzisiaj dzień?'],
    'ask battery': ['Ile mam baterii?'],
    'ask today': ['Co mam dzisiaj?', 'Co dziś?'],
    'ask tomorrow': ['Co mam jutro?'],
    'ask agents': ['Co robi Claude?', 'Czy Codex skończył?'],
    'talk hello': ['Cześć', 'Hej Zody'],
    'talk thanks': ['Dzięki', 'Dziękuję'],
    'talk help': ['Pomoc', 'Co potrafisz?'],
    'talk approve': ['Tak', 'Zatwierdź'],
    pause: ['Pauza', 'Stop'],
    resume: ['Kontynuuj', 'Wznów'],
    unknown: ['Napisz wiersz', 'Kto wczoraj wygrał?', 'W następnym tygodniu wyjeżdżam'],
  },
  ru: {
    'timer 25': ['Таймер на 25 минут', 'Поставь таймер на двадцать пять минут', 'Засеки 25 мин'],
    'timer 30': ['Таймер на полчаса'],
    'timer 90': ['Таймер на полтора часа'],
    'timer 60': ['Поставь таймер на 1 час'],
    'timerOp pause': ['Поставь таймер на паузу', 'Останови таймер'],
    'timerOp reset': ['Сбрось таймер', 'Отмени таймер', 'Выключи таймер'],
    'timerOp start': ['Продолжи таймер'],
    'ask timer': ['Сколько времени осталось?', 'Сколько осталось?'],
    'focus true': ['Запусти помодоро'],
    'focus false': ['Заверши помодоро'],
    'music pause': ['Поставь музыку на паузу', 'Останови музыку', 'Выключи музыку'],
    'music play': ['Включи музыку', 'Продолжи музыку'],
    'music next': ['Следующая песня', 'дальше', 'Пропусти этот трек'],
    'music prev': ['Предыдущая песня'],
    'ask music': ['Что играет?', 'Что сейчас играет?', 'Что это за песня?', 'Какая это песня?'],
    'volume up': ['Громче', 'Увеличь громкость', 'Сделай погромче'],
    'volume down': ['Тише', 'Уменьши громкость'],
    'volume set 40': ['Громкость на 40%', 'Громкость 40', 'Увеличь громкость до 40'],
    'volume mute': ['Выключи звук', 'Без звука'],
    'volume unmute': ['Включи звук'],
    'todo Купить молоко': ['Добавь купить молоко в список дел', 'Добавь купить молоко в задачи', 'Todo: купить молоко', 'Новая задача: купить молоко', 'Запиши в список: купить молоко'],
    'ask todos': ['Какие у меня задачи?', 'Покажи список дел'],
    'ask time': ['Который час?', 'Сколько времени?'],
    'ask date': ['Какой сегодня день?', 'Какое сегодня число?'],
    'ask battery': ['Сколько заряда батареи?'],
    'ask today': ['Что сегодня?', 'Что у меня сегодня?'],
    'ask tomorrow': ['Что у меня завтра?'],
    'ask agents': ['Что делает Claude?', 'Codex закончил?'],
    'talk hello': ['Привет', 'Доброе утро'],
    'talk thanks': ['Спасибо'],
    'talk help': ['Помощь', 'Что ты умеешь?'],
    'talk approve': ['Да', 'Подтверждаю', 'Разреши'],
    pause: ['Пауза', 'Стоп'],
    resume: ['Продолжай'],
    unknown: ['Напиши стихотворение', 'Кто вчера выиграл?', 'На следующей неделе я уезжаю'],
  },
  ja: {
    'timer 25': ['25分タイマー', 'タイマーを25分にセットして', '二十五分のタイマー', '２５分計って'],
    'timer 30': ['30分タイマーお願いします'],
    'timer 90': ['1時間半のタイマー', '90分タイマー'],
    'timer 60': ['1時間のタイマー'],
    'timerOp pause': ['タイマーを止めて', 'タイマーを一時停止'],
    'timerOp reset': ['タイマーをリセット', 'タイマーをキャンセルして'],
    'timerOp start': ['タイマーを再開'],
    'ask timer': ['あと何分?', '残り時間は?'],
    'focus true': ['ポモドーロを開始', '集中モード'],
    'focus false': ['集中モードを終了'],
    'music pause': ['音楽を止めて', '曲を一時停止'],
    'music play': ['音楽を再生して', '音楽をかけて'],
    'music next': ['次の曲', '次', 'この曲をスキップして'],
    'music prev': ['前の曲'],
    'ask music': ['この曲は何?', '何が流れてる?'],
    'volume up': ['音量を上げて', '音を大きくして'],
    'volume down': ['音量を下げて', '音を小さくして'],
    'volume set 40': ['音量を40%にして', '音量40', '音量を40まで上げて'],
    'volume mute': ['ミュート', '音を消して'],
    'volume unmute': ['ミュートを解除'],
    'todo 牛乳を買う': ['牛乳を買うをやることに追加', '牛乳を買うをタスクに追加して', 'タスク:牛乳を買う', 'Todo: 牛乳を買う', 'やることリストに牛乳を買うを追加'],
    'ask todos': ['やることリストを見せて', 'タスクは何?'],
    'ask time': ['今何時?', '何時ですか?'],
    'ask date': ['今日は何日?', '今日は何曜日?'],
    'ask battery': ['バッテリーの残りは?'],
    'ask today': ['今日の予定は?', '今日は何がある?'],
    'ask tomorrow': ['明日の予定は?'],
    'ask agents': ['Claudeは何をしてる?', 'Codexは終わった?'],
    'talk hello': ['こんにちは', 'おはよう'],
    'talk thanks': ['ありがとう'],
    'talk help': ['ヘルプ', '何ができる?'],
    'talk approve': ['はい', '承認'],
    pause: ['止めて', '一時停止'],
    resume: ['再開', '続けて'],
    unknown: ['詩を書いて', '昨日は誰が勝った?', '来週は旅行に行く'],
  },
  ko: {
    'timer 25': ['25분 타이머', '타이머 25분 맞춰 주세요', '이십오분 타이머', '타이머 25분으로 설정해'],
    'timer 30': ['30분 타이머', '반시간 타이머'],
    'timer 90': ['한 시간 반 타이머', '1시간 30분 타이머'],
    'timer 60': ['한 시간 타이머'],
    'timerOp pause': ['타이머 멈춰', '타이머 일시정지'],
    'timerOp reset': ['타이머 취소', '타이머 초기화해', '타이머 꺼'],
    'timerOp start': ['타이머 계속'],
    'ask timer': ['얼마나 남았어?', '몇 분 남았어?'],
    'focus true': ['뽀모도로 시작'],
    'focus false': ['집중 모드 종료'],
    'music pause': ['음악 멈춰', '노래 꺼', '음악 정지'],
    'music play': ['음악 틀어', '노래 재생해', '음악 켜'],
    'music next': ['다음 노래', '다음', '이 노래 건너뛰어'],
    'music prev': ['이전 곡'],
    'ask music': ['이 노래 제목 뭐야?', '무슨 노래야?'],
    'volume up': ['소리 키워', '볼륨 올려', '더 크게'],
    'volume down': ['소리 줄여', '볼륨 낮춰'],
    'volume set 40': ['볼륨 40%로 해줘', '볼륨 40', '볼륨을 40까지 올려'],
    'volume mute': ['음소거', '소리 꺼'],
    'volume unmute': ['음소거 해제', '소리 켜'],
    'todo 우유 사기': ['우유 사기 할 일에 추가해', '우유 사기를 할 일 목록에 추가해줘', '할 일: 우유 사기', 'Todo: 우유 사기', '할 일에 우유 사기 추가'],
    'ask todos': ['할 일 뭐 있어?', '할 일 목록 보여줘'],
    'ask time': ['지금 몇 시야?'],
    'ask date': ['오늘 며칠이야?', '오늘 무슨 요일이야?'],
    'ask battery': ['배터리 얼마나 있어?'],
    'ask today': ['오늘 일정 뭐야?', '오늘 뭐 있어?'],
    'ask tomorrow': ['내일 일정 알려줘'],
    'ask agents': ['Claude 뭐 하고 있어?', 'Codex 끝났어?'],
    'talk hello': ['안녕', '안녕하세요'],
    'talk thanks': ['고마워', '감사합니다'],
    'talk help': ['도움말', '뭐 할 수 있어?'],
    'talk approve': ['네', '승인'],
    pause: ['멈춰', '일시정지'],
    resume: ['계속', '재생'],
    unknown: ['시를 써줘', '어제 누가 이겼어?', '다음 주에 여행 가'],
  },
  zh: {
    'timer 25': ['25分钟计时器', '设一个25分钟的计时器', '二十五分钟倒计时', '定时25分钟'],
    'timer 30': ['半小时计时器', '半个小时的定时器'],
    'timer 90': ['一个半小时计时器', '1小时30分钟计时器'],
    'timer 60': ['一小时计时器', '一个小时的计时器'],
    'timerOp pause': ['暂停计时器', '停止计时'],
    'timerOp reset': ['取消计时器', '重置计时器', '关掉计时器'],
    'timerOp start': ['继续计时'],
    'ask timer': ['还剩多久？', '剩余时间'],
    'focus true': ['开始番茄钟', '专注模式'],
    'focus false': ['结束专注'],
    'music pause': ['暂停音乐', '停止音乐', '关掉音乐'],
    'music play': ['播放音乐', '继续播放音乐', '打开音乐'],
    'music next': ['下一首', '下一首歌', '跳过这首歌'],
    'music prev': ['上一首', '上一首歌'],
    'ask music': ['这是什么歌？', '正在播放什么？'],
    'volume up': ['调高音量', '声音大一点', '大声点'],
    'volume down': ['调低音量', '声音小一点', '小声点'],
    'volume set 40': ['音量调到40%', '音量40', '把音量调高到40'],
    'volume mute': ['静音', '关掉声音'],
    'volume unmute': ['取消静音', '打开声音'],
    'todo 买牛奶': ['把买牛奶加到待办', '把买牛奶添加到我的待办清单', '待办：买牛奶', 'Todo: 买牛奶', '添加待办 买牛奶'],
    'ask todos': ['待办有哪些？', '显示我的待办'],
    'ask time': ['现在几点？'],
    'ask date': ['今天几号？', '今天星期几？'],
    'ask battery': ['还有多少电量？'],
    'ask today': ['今天有什么安排？', '今天的日程'],
    'ask tomorrow': ['明天有什么安排？'],
    'ask agents': ['Claude在做什么？', 'Codex完成了吗？'],
    'talk hello': ['你好', '早上好'],
    'talk thanks': ['谢谢', '谢谢你'],
    'talk help': ['帮助', '你能做什么？'],
    'talk approve': ['是', '批准', '同意'],
    pause: ['暂停', '停'],
    resume: ['继续', '播放'],
    unknown: ['写一首诗', '昨天谁赢了？', '下一步怎么做', '下周我去旅行'],
  },
};

describe('çekirdek diller', () => {
  for (const [id, cases] of Object.entries(CORE)) it(LANGS.find(l => l.id === id)!.name, () => check(all[id]!, cases));
  it('onay sözü hiçbir dilde eylem üretmez', () => {
    const yes = { tr: 'evet', en: 'yes', de: 'ja', fr: 'oui', es: 'sí', pt: 'sim', it: 'sì', pl: 'tak', ru: 'да', ja: 'はい', ko: '네', zh: '是' };
    for (const [id, say] of Object.entries(yes)) expect(all[id]!.parse(say, NOW), id).toEqual({ kind: 'talk', topic: 'approve' });
  });
});

describe('seçili dil', () => {
  it('İngilizce seçilince sohbet İngilizce komutla çalışır, örnekler İngilizcedir', async () => {
    vi.resetModules();
    vi.stubGlobal('localStorage', { getItem: () => 'en', setItem: () => {} });
    try {
      const chat = await import('../src/lib/chat');
      const modules = { agents: true, music: true, today: true, system: true };
      const world = { now: NOW, agents: [], approvals: [], music: null, today: null, battery: null, modules } as unknown as import('../src/lib/chat').World;
      const ask = (text: string) => chat.think([chat.rulesBrain, chat.jobsBrain], { text, via: 'text', world });
      expect((await ask('add a meeting tomorrow at 10')).steps?.[0]).toEqual({ action: 'today.event_add', args: { title: 'Meeting', date: '2026-10-23', time: '10:00' } });
      expect((await ask('review my forks')).job?.template).toBe('forks');
      expect((await ask('write me a poem')).chips).toEqual(en.examples.slice(0, 3));
    } finally {
      vi.unstubAllGlobals();
      vi.resetModules();
    }
  });
});
