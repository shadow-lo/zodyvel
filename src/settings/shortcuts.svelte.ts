// Kısayol satırları ve kaydedici: Kısayollar sayfası hepsini, Çember menü sayfası kendi satırını gösterir (Combo.svelte).
// Kayıt sırasında kısayollar bırakılır; yoksa mevcut birleşime basmak pencereye hiç ulaşmazdı.
import { onMount } from 'svelte';
import { call, on } from '../lib/ipc';
import { readCombo } from '../lib/shortcuts';
import { data } from '../lib/store.svelte';
import type { ShortcutAction, ShortcutStatus } from '../lib/types';
import type { IconName } from './Icon.svelte';
import { update } from './state.svelte';

type Statuses = Partial<Record<ShortcutAction, ShortcutStatus>>;

export const ROWS: { id: ShortcutAction; icon: IconName; title: string; text: string }[] = [
  { id: 'toggle', icon: 'island', title: 'Adayı aç / küçült', text: 'Her yerden; tekrar basınca küçültür.' },
  { id: 'approve', icon: 'ai', title: 'Onayla', text: 'Yalnız adada bir onay kartı görünürken; diğer zamanlarda tuşlar uygulamalara gider.' },
  { id: 'deny', icon: 'ai', title: 'Reddet', text: 'Onayla ile aynı kural: yalnız kart görünürken.' },
  { id: 'mute', icon: 'sound', title: 'Sesleri kapat / aç', text: 'Her yerden; ada kısa bir notla durumu gösterir.' },
  { id: 'write', icon: 'ai', title: 'Yazma sahnesi', text: 'Her yerden; açık oturuma ya da yeni göreve yazarsın. Yalnız Yapay zekâ → Yazma sahnesi açıkken.' },
  { id: 'approval', icon: 'ai', title: 'Onaya git', text: 'Her yerden; bekleyen onay ya da soru kartını adada açar (katladığın kart da gelir). Yalnız Yapay zekâ → Onaya ve terminale git kısayolları açıkken.' },
  { id: 'terminal', icon: 'ai', title: 'Terminale git', text: 'Her yerden; onay bekleyen ya da seni bekleyen oturumun penceresini öne getirir, yoksa seçili oturumunkini. Onaya git ile aynı kural.' },
  { id: 'stop', icon: 'ai', title: 'Acil durdur', text: 'Her yerden; Zody eylem kartlarını siler, çalışan isteğini iptal eder ve erişim seviyesini bu oturum için Kapalı yapar. Seviyeyi Zody asistanı sayfasından yeniden seçersin.' },
  { id: 'search', icon: 'spark', title: 'Arama çubuğu', text: 'Her yerden; hesap, uygulama, Zodyvel ayarı ya da web araması; Tab ile Zody. Yalnız Bilgisayar → Arama çubuğu açıkken. Alt+Boşluk, Win+Boşluk ve Ctrl+Alt+Boşluk önerilmez (PowerToys Run, giriş dili, Claude hızlı giriş).' },
  { id: 'ask', icon: 'spark', title: "Zody'ye sor", text: "Her yerden; adayı açmadan ekranın üstünde tek satır: hesap orada yapılır, sayaç, yapılacak ve sorular Zody'ye gider. Yalnız Zody asistanı → Zody'ye sor açıkken." },
  { id: 'widgets', icon: 'island', title: "Widget çekmecesi", text: "Widget'lar ekranın sağından kayarak gelir. Fare çekilince, Esc'e basınca ya da tekrar basınca geri gider. Yalnız widget'lar yan çentikteyken." },
  { id: 'ring', icon: 'spark', title: 'Çember menü', text: 'Her yerden; menü imlecin yerinde açılır. Kısa basınca açık kalır. Basılı tutup bir öğeye gidersen bırakınca o açılır. Yalnız Çember menü açıkken.' },
  { id: 'profiles', icon: 'profiles', title: 'Profil seç', text: 'Her yerden; profillerin adada yan yana çıkar. Oklar, 1–8 ya da yeniden bu kısayol seçer, Enter geçer, Esc kapatır.' },
  { id: 'tabs', icon: 'island', title: 'Sekmeler arası geç', text: 'Yalnız ada açıkken: üst çubukta sıradaki sekmeye geçer, Shift ile öncekine. Ada kapalıyken tuşlar uygulamalara gider. Üst çubukta fare tekerleği de aynı işi görür.' },
];

export class Recorder {
  status = $state.raw<Statuses>({});
  recording = $state<ShortcutAction | null>(null);
  hint = $state<string | null>(null);

  /** Bileşen kurulurken çağrılır. */
  constructor() {
    onMount(() => {
      void call<Statuses>('shortcuts_status').then(s => s && (this.status = s));
      const off = on<Statuses>('shortcuts://status', s => (this.status = s));
      return () => {
        this.stop();
        off();
      };
    });
  }

  toggle(id: ShortcutAction) {
    if (this.recording === id) return this.stop();
    this.recording = id;
    this.hint = null;
    void call('shortcuts_pause', { paused: true });
  }

  stop = () => {
    if (!this.recording) return;
    this.recording = null;
    void call('shortcuts_pause', { paused: false });
  };

  onkeydown = (e: KeyboardEvent) => {
    const id = this.recording;
    if (!id) return;
    e.preventDefault();
    e.stopPropagation();
    const result = readCombo(e);
    if (result.kind === 'wait') return;
    if (result.kind === 'cancel') return this.stop();
    if (result.kind === 'invalid') {
      this.hint = result.reason;
      return;
    }
    const taken = ROWS.find(r => r.id !== id && data.settings.shortcuts[r.id] === result.combo);
    if (taken) {
      this.hint = `${result.combo} zaten "${taken.title}" için kullanılıyor.`;
      return;
    }
    this.stop();
    void update(s => (s.shortcuts[id] = result.combo));
  };
}
