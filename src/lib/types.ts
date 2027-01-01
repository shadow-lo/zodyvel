// Modüllerin arayüze taşıdığı veri sözleşmesi. Rust çekirdeği aynı biçimi üretecek.

export type AgentTool = 'claude' | 'codex';
export type AgentStatus = 'running' | 'waiting_input' | 'waiting_approval' | 'done' | 'error';

/** L1: limite takılmış turun bekleyişi. */
export interface LimitHold {
  /** Limitin yenileneceği an (ms); bilinmiyorsa (durum satırı yok, haftalık limit) null. */
  resetsAt: number | null;
  /** Limit yenildi, "Devam" bekleniyor. */
  ready: boolean;
}

export interface AgentSession {
  id: string;
  tool: AgentTool;
  /** Görünen ad: sohbetin başlığı ("Naber"); başlık yoksa proje/klasör adı. */
  project: string;
  /** Kategori: proje ya da klasör adı ("İlker"). Eski sürümden gelen veride olmayabilir. */
  category?: string;
  status: AgentStatus;
  step: string;
  startedAt: number;
  /** Son olay (Unix ms). */
  lastSeen: number;
  /** Arayüzün hesabı: uzun süredir bekliyor/bitti, gezegeni uyuyor. */
  asleep?: boolean;
  demo: boolean;
  /** Son adımlar, eskiden yeniye (en çok 30). */
  steps: AgentStep[];
  /** Oturumun çalıştığı pencerenin uygulaması ("WindowsTerminal.exe"…); doluysa "Terminale git" var. */
  app: string | null;
  /** Geçerli durumun başladığı an (Unix ms); bekleme hatırlatması buna bakar. */
  statusSince: number;
  /** Son turun başlangıcı ve bitişi (Unix ms); tur sürerken bitiş null. */
  turnStartedAt: number | null;
  turnEndedAt: number | null;
  /** Bu turda değişen farklı dosya sayısı. */
  turnFiles: number;
  /** Bu turda değişen dosyalar, ilk değişene göre sırayla. */
  changed: ChangedFile[];
  /** Ajanın kendi yapılacaklar listesi. */
  todos: AgentTodo[];
  /** Son turun sonunda ajanın yazdığı cevap (Markdown, kırpılmış). */
  lastReply: string | null;
  /** G1: adadaki onay süresi doldu, karar araçta bekliyor (oturum ilerleyene kadar). */
  missed?: boolean;
  /** L1: tur plan limitine takıldı; köprü limit yenilenince devam kararını bekliyor. */
  limit?: LimitHold | null;
  /** Son tur biterken süren arka plan işleri. */
  background?: BackgroundTask[];
  /** Ajan yanıtladı ama arka plan işi sürüyor: durum "running" kalır, iş bitince araç kendiliğinden devam eder. */
  holding?: boolean;
  /** Kullanıcı turu durdurdu (adım yazısı dile göre değişir, karşılaştırılmaz). */
  stopped?: boolean;
  /** Limit yenilenince kendiliğinden sürdü. */
  resumed?: boolean;
  /** Bu istekte otomatik modun engellediği işlemler, eskiden yeniye. */
  denied?: DeniedAction[];
  /** İzin kipi: "default", "plan", "acceptEdits", "bypassPermissions"… */
  mode: string | null;
  /** Oturumun klasörü. */
  folder: string | null;
  /** Hangi AI aracı hesabının oturumu (limit kartı); yalnız widget pencerelerine gider. */
  account?: 1 | 2;
  /** Şu an çalışan alt ajan sayısı. */
  subagents: number;
  /** Sıradaki notlar, eskiden yeniye. */
  notes: AgentNote[];
  /** Not gönderilebilir (AI aracı, adadan onay modu, yeni köprü). */
  canNote: boolean;
  /** Boştaki oturuma adadan görev gönderilebilir (tur sonunda bekleyen köprü var). */
  canTask: boolean;
  /** Zodyvel'in yazma sahnesinden başlattığı görevin numarası (Zody'de rozet); Zodyvel kapanınca düşer. */
  taskNo?: number | null;
  /** Raftan bırakılan dosya bu oturuma gerçekten eklenir (Zodyvel'in başlattığı, süreci açık görev); değilse
   * yol panoya kopyalanır ve pencere öne gelir (K5). */
  attach?: boolean;
}

export interface BackgroundTask {
  id: string;
  /** "shell", "subagent"… */
  kind: string;
  name: string;
  /** Kendiliğinden bitmesi beklenmeyen iş (geliştirme sunucusu, izleme): "Bitti"yi bekletmez. */
  open: boolean;
  /** Ajan yanıtlarken arkada ilk görüldüğü an (Unix ms). */
  since: number;
}

export interface DeniedAction {
  id: number;
  action: string;
  detail: string;
  /** Metin `detail`den uzun; tamamı yalnız oturum ayrıntısında (`full`) gelir. */
  more: boolean;
  full: string | null;
  /** Metnin tamamı elde yok (çok uzun). */
  clipped: boolean;
  reason: string;
  /** Yeniden denemenin bir anlamı var (otomatik mod bir karar vermiş). */
  retry: boolean;
  at: number;
  sub: boolean;
  /** Yeniden denenmesi istendi; sonucu bekleniyor. */
  sent: boolean;
}

/** Yeni görev için son kullanılan klasörler (Rust: list_recent_projects). */
export interface RecentProject {
  path: string;
  name: string;
  lastUsed: number;
}

/** Kapanmış AI aracı oturumu; `--resume` ile kaldığı yerden sürer (Rust: list_closed_sessions). */
export interface ClosedSession {
  sessionId: string;
  cwd: string;
  project: string;
  firstPrompt: string;
  endedAt: number;
}

/** Yeni görevin izin kipi: "Sorarak" (default) ya da "Düzenlemeler serbest" (acceptEdits). */
export type TaskPermission = 'default' | 'acceptEdits';

/** Arka planda başlatılan görevin süreci hatayla bitti (Rust olayı "task-failed"). */
export interface TaskFailed {
  sessionId: string;
  taskNo?: number | null;
  message: string;
}

export type TodoStatus = 'pending' | 'in_progress' | 'completed';

export interface AgentTodo {
  text: string;
  /** Sürerken gösterilen biçim; araç vermediyse boş. */
  active: string;
  status: TodoStatus;
}

export interface ChangedFile {
  path: string;
  name: string;
  added: number;
  removed: number;
  /** Dosyayı son değiştiren adım (fark için). */
  step: number;
}

export interface AgentNote {
  id: number;
  text: string;
  /** true: bir sonraki araç çağrısında araya girer; false: tur biterken. */
  now: boolean;
  at: number;
}

/** Oturumun bağlam doluluğu (Rust usage::SessionContext). */
export interface SessionContext {
  model: string | null;
  tokens: number;
  window: number;
}

export type StepKind =
  | 'prompt' | 'read' | 'edit' | 'write' | 'bash' | 'search' | 'web'
  | 'agent' | 'plan' | 'question' | 'approval' | 'tool' | 'done' | 'error';
export type StepState = 'now' | 'done' | 'failed';

export interface AgentStep {
  id: number;
  kind: StepKind;
  /** Kısa hedef: dosya adı, komut… */
  target: string;
  /** Tür tek başına anlatmadığında (bilinmeyen araç, onay kararı, tur özeti). */
  label: string;
  at: number;
  state: StepState;
  /** Alt ajanın attığı adım. */
  sub: boolean;
}

/** Ayrıntı ekranında bir adımın içeriği (istenince Rust üretir). */
export interface StepContent {
  kind: 'file' | 'diff' | 'output' | 'none';
  path: string | null;
  lines: { n: number | null; text: string; mark: 'add' | 'del' | null }[];
  note: string | null;
}

export interface QuestionOption {
  label: string;
  description: string;
}

export interface Question {
  question: string;
  header: string;
  options: QuestionOption[];
  multiSelect: boolean;
}

/** Onay kartında dosya bazında "+N −M". */
export interface FileStat {
  path: string;
  name: string;
  added: number;
  removed: number;
}

/** İstekte bulunan risk (Rust `hook/src/risk.rs`). Boş liste "güvenli" demek değildir: yalnız tanınanlar işaretlenir. */
export interface ApprovalRisk {
  kind: 'delete' | 'write' | 'push';
  /** Klasör, joker ya da çok sayıda dosya siliyor. */
  bulk: boolean;
  /** Gerçek hedef (bağlantı çözülmüş yol ya da "origin/main"); anlaşılmıyorsa boş ya da ham metin. */
  target: string;
  /** Hedef projenin dışında; null: komuttan anlaşılmıyor. */
  outside: boolean | null;
  /** Yazan yol bir bağlantı; `target` gerçek hedefidir. */
  link: boolean;
  /** Komutun bu riski taşıyan parçası. */
  part: string;
}

export interface ApprovalRequest {
  id: string;
  sessionId: string;
  tool: AgentTool;
  project: string;
  /** permission: Onayla/Reddet · question: seçenekli sorular · plan: plan modunda sunulan plan */
  kind: 'permission' | 'question' | 'plan';
  action: string;
  /** Tek satırlık özet; geride metin kaldıysa "…" ile biter ve `full` doludur. */
  detail: string;
  /** Özet eksikse onaylanacak metnin tamamı (çok satırlı ya da uzun komut). */
  full: string | null;
  /** Metnin tamamı elde yok (çok uzun): adadan izin verilemez, yalnız reddedilir. */
  clipped: boolean;
  /** Doluysa izin yalnız tam kartta, tek seferlik verilir (kısayol, küçük kart, telefon ve "her zaman" yok). */
  risks: ApprovalRisk[];
  questions: Question[];
  createdAt: number;
  /** Yalnız adadan karar verilebilen canlı isteklerde dolu. */
  expiresAt: number | null;
  /** false: karar ilgili araçta verilir, kart yalnız bilgi verir. */
  actionable: boolean;
  /** Araç, adadaki süre dolmadan beklemeyi bıraktı (eski kayıtta kanca süresi kısa). */
  closedEarly: boolean;
  /** Adadan hiç cevaplanamaz (yalnız izle, Codex sorusu, araç bildirimi); süre dolmuş değil. */
  nativeOnly: boolean;
  /** Dosya değiştiren isteklerde dosya bazında satır sayıları. */
  files: FileStat[];
  /** "Her zaman izin ver" seçeneğinin açıklaması (ne izinli olacak, nereye yazılacak); yoksa seçenek yok. */
  always: string | null;
  /** Yalnız plan isteklerinde: planın Markdown metni. */
  plan: string | null;
  demo: boolean;
}

/** Hafif Zody durumu (Rust `zody://state`): onay/soru bekliyor > çalışıyor > boşta. */
export type ZodyState = 'waiting' | 'working' | 'idle';

export interface AgentsSnapshot {
  agents: AgentSession[];
  approvals: ApprovalRequest[];
  lastEvents: { claude: number | null; codex: number | null };
}

export type ConnectionMode = 'interactive' | 'observe';

export interface Inspection {
  provider: AgentTool;
  path: string;
  exists: boolean;
  installed: boolean;
  mode: ConnectionMode | null;
  events: string[];
  legacy: number;
  error: string | null;
  hookReady: boolean;
  /** Adadan onay kurulu ama kayıtlar eski (seçenekli sorular adadan cevaplanamaz). */
  needsUpdate: boolean;
  lastEventAt: number | null;
}

export interface SetupPreview {
  id: string;
  provider: AgentTool;
  path: string;
  backupPath: string | null;
  changes: string[];
  content: string;
}

/** AI aracı durum satırı köprüsünün durumu (Rust agents/statusline.rs StatusInspection). */
export interface StatusInspection {
  path: string;
  installed: boolean;
  /** Kullanıcının kendi durum satırı komutu (kuruluysa içinde saklanan). */
  original: string | null;
  error: string | null;
  hookReady: boolean;
}

/** Plan limitinin bir penceresi: kullanılan yüzde ve sıfırlanma anı (ms). */
export interface LimitWindow {
  pct: number;
  resetsAt: number;
}

/** Z7: bir AI aracı hesabının limit kartı (Rust statusline.rs Account). Her zaman iki tane gelir (özellik açıkken). */
export interface PlanAccount {
  slot: 1 | 2;
  /** Kullanıcının verdiği ad; boşsa "1. hesap". */
  label: string;
  /** AI aracı ayar klasörü; 2. hesap seçilmediyse ve veri yoksa boş. */
  dir: string;
  /** Son yazan AI aracının giriş noktası ("cli", masaüstü…); bilinmiyorsa boş. */
  entry: string;
  fiveHour: LimitWindow | null;
  sevenDay: LimitWindow | null;
  /** Son görülme (ms); 0: hiç veri yok. */
  at: number;
}

export interface NowPlaying {
  title: string;
  artist: string;
  app: string;
  playing: boolean;
  positionMs: number;
  durationMs: number;
  /** Konumun ölçüldüğü an (Unix ms); çalarken konum buradan ileri sayılır. */
  updatedAt: number;
  artId: string | null;
  canToggle: boolean;
  canNext: boolean;
  canPrev: boolean;
  /** Uygulama konuma gitmeye izin veriyor mu. */
  canSeek: boolean;
  demo: boolean;
}

export interface MusicUpdate {
  now: NowPlaying | null;
  /** Yalnız kapak değiştiğinde dolu (data: adresi). */
  art: string | null;
}

export interface VolumeState {
  /** 0–100 */
  level: number;
  muted: boolean;
  device: string | null;
}

/** Kontroller ekranı. null: bu bilgisayarda yok ya da okunamadı. */
export interface ControlsState {
  wifi: boolean | null;
  wifiName: string | null;
  bluetooth: boolean | null;
  volume: VolumeState | null;
  dark: boolean | null;
}

/** Etkin bir ses çıkışı aygıtı. */
export interface AudioOutput {
  id: string;
  /** Aygıtın gerçek adı ("Razer Barracuda X (BT)"). */
  name: string;
  /** Aygıt türü ("Kulaklıklar"); null: ad zaten türü söylüyor. */
  kind: string | null;
  /** Şu an varsayılan olan. */
  default: boolean;
}

export interface OutputSwitch {
  controls: ControlsState;
  outputs: AudioOutput[];
}

export interface CalEvent {
  id: number;
  /** Yerel tarih, "2026-10-14". */
  date: string;
  /** "14:00"; null: gün boyu. */
  time: string | null;
  title: string;
  /** Ajanda (Faz 5b). Eski etkinliklerde yok: süresiz, tekrarsız, tam saatinde haber. */
  minutes?: number;
  color?: string;
  repeat?: Repeat;
  /** `repeat` 'days' iken: bit 0 Pazartesi … bit 6 Pazar. */
  days?: number;
  notify?: boolean;
  /** Kaç dakika önce haber verilir. */
  lead?: number;
  /** Telefon eşliyse hatırlatma telefonda da çalar (varsayılan açık). */
  phone?: boolean;
}

export type Repeat = 'none' | 'daily' | 'weekdays' | 'days';

/** Yeni plan / düzenleme formu (Rust `PlanForm`). */
export interface PlanForm {
  date: string;
  time: string | null;
  title: string;
  minutes: number;
  color: string;
  repeat: Repeat;
  days: number;
  notify: boolean;
  lead: number;
  phone: boolean;
}

/** Rust `phone::Status` (Ayarlar › Telefon). */
export interface PhoneDevice {
  id: string;
  name: string;
  pairedAt: number;
  lastSeen: number;
  connected: boolean;
  /** O9: Key Attestation doğrulandı (donanım anahtarı + parmak izi/PIN şartı). `false` → "Korumasız", kısıtlı. */
  hw: boolean;
  /** "strongbox" | "tee" | "" */
  hwLevel: string;
  /** Korumasızsa kısa neden. */
  hwWhy: string;
  /** G4: 30 günden uzun süredir bağlanmadı; bağlanınca yeniden eşleştirme istenir. */
  expired: boolean;
}
export interface PhoneStatus {
  enabled: boolean;
  listening: boolean;
  addr: string | null;
  problem: string | null;
  devices: PhoneDevice[];
  pairingOpen: boolean;
  pairCode: { name: string } | null;
  audit: string[];
}
export interface PhonePairStart {
  svg: string;
  addr: string;
  expiresInSecs: number;
}

/** Saati gelen etkinlik (Rust today://event-due); `more`: aynı anda gelen diğerleri. */
export interface EventDue {
  key: number;
  id: number;
  title: string;
  time: string;
  more: number;
  /** Kaç dakika önce haber verildi (0: tam saatinde) ve planın rengi. Eski olaylarda yok. */
  lead?: number;
  color?: string;
}

export interface Todo {
  id: number;
  text: string;
  done: boolean;
  /** Z6: proje etiketi (git deposu adı); boş: etiketsiz. */
  tag: string;
}

/** Zodymetre (K8, Faz 5a): adlı, süreli, renkli zamanlayıcı; aynı anda en çok üç (Rust today.rs Meter). */
export interface MeterState {
  id: number;
  name: string;
  /** "#5b9cff"; boş: vurgu rengi. */
  color: string;
  /** Dolunca ses. */
  sound: boolean;
  minutes: number;
  /** Çalışıyorsa bitiş anı (Unix ms). */
  endsAt: number | null;
  /** Duraklatılmışken kalan; 0: doldu. */
  leftMs: number;
  /** Bugün kaç kez doldu ve toplamı (`day` yerel tarih; değişince sıfırlanır). */
  day: string;
  rounds: number;
  doneMs: number;
}

/** Süre gösterimi için yeter: Zodymetre ya da süreli mod. */
export type TimerState = Pick<MeterState, 'minutes' | 'endsAt' | 'leftMs'>;

/** Zodymetre doldu (`today://timer-done`): Bitiş bildirimi. */
export interface MeterDone {
  id: number;
  name: string;
  color: string;
  minutes: number;
  rounds: number;
  totalMs: number;
}

/** Odak (Pomodoro) aşaması; süreler today/focus.rs ile aynı. Faz 5a'dan beri modun içinde döner. */
export type FocusPhase = 'work' | 'break' | 'longBreak';

export interface FocusState {
  phase: FocusPhase;
  /** Kaçıncı odak (1–4); molada az önce biten odağın sırası. */
  round: number;
}

/** Bir odak aşaması doldu (`today://focus`); `next` null: döngü tamam. */
export interface FocusStep {
  ended: FocusPhase;
  next: FocusState | null;
}

export interface AppRef {
  name: string;
  /** Tam yol (.exe; açılacaklarda .lnk/.url da olur). */
  path: string;
}

export type ModeIcon = 'brief' | 'book' | 'moon' | 'game' | 'star' | 'leaf';

/** Mod tanımı (Faz 5a, K4; Rust today/modes.rs ModeDef). */
export interface ModeDef {
  id: string;
  name: string;
  icon: ModeIcon;
  color: string;
  /** 0: süresiz. */
  minutes: number;
  /** Mod açıkken çentikte yalnız AI bildirimleri ve kendi Zodymetre/mod Bitişleri. */
  onlyAi: boolean;
  /** true: müziğe dokunulmaz; false: başlarken duraklatılır. */
  music: boolean;
  /** Mod açıkken Zody'nin sesleri kısılır. */
  quiet: boolean;
  /** Modun içinde 25/5 odak döngüsü ("Odak modu" özelliği açıksa). */
  focus: boolean;
  closeApps: AppRef[];
  openApps: AppRef[];
}

/** Açık mod (Rust ModeRun). */
export interface ModeRun {
  id: string;
  startedAt: number;
  /** Seçilen süre; 0: süresiz. */
  minutes: number;
  endsAt: number | null;
  leftMs: number;
  paused: boolean;
  focus: FocusState | null;
  phaseEndsAt: number | null;
  phaseLeftMs: number;
  closed: AppRef[];
  /** Kapatılmak istenip kapanmayanlar (açık pencere kaldı; zorlanmadı). Eski kayıtta yok. */
  leftOpen?: string[];
}

/** Mod bitti (`today://mode-done`, elle bitirilince de): Mod Bitişi. */
export interface ModeDone {
  id: string;
  name: string;
  icon: ModeIcon;
  color: string;
  minutes: number;
  /** Bu modun kapattığı uygulamalar (yeniden açma düğmesi). */
  reopen: string[];
}

/** Bugün: takvim, yapılacaklar, Zodymetreler ve Modlar (Rust today.json). */
export interface TodayData {
  version: number;
  events: CalEvent[];
  todos: Todo[];
  meters: MeterState[];
  modes: ModeDef[];
  mode: ModeRun | null;
  reopen: AppRef[];
  nextId: number;
}

export type TodayOp =
  | ({ op: 'addEvent' } & (PlanForm | { date: string; time: string | null; title: string }))
  | { op: 'editEvent'; id: number; plan: PlanForm }
  | { op: 'removeEvent'; id: number }
  | { op: 'loopDay'; date: string; on: boolean }
  | { op: 'addTodo'; text: string; tag?: string }
  | { op: 'tagTodo'; id: number; tag: string }
  /** Bitenleri siler; `tag` verilirse yalnız o etikettekileri ('' etiketsizler). */
  | { op: 'clearDone'; tag?: string }
  | { op: 'toggleTodo'; id: number }
  | { op: 'removeTodo'; id: number }
  /** Zodymetre komutları; `id` yoksa ilk Zodymetre. */
  | { op: 'timerSet'; id?: number; minutes: number }
  | { op: 'timerStart'; id?: number }
  | { op: 'timerPause'; id?: number }
  | { op: 'timerReset'; id?: number }
  /** Süre ekler (çentikteki "+5 dk"); dolmuş Zodymetre bu kadar süreyle yeniden başlar. */
  | { op: 'timerAdd'; id?: number; minutes: number }
  | { op: 'meterAdd'; name: string; minutes: number; color: string; sound: boolean }
  | { op: 'meterEdit'; id: number; name: string; minutes: number; color: string; sound: boolean }
  | { op: 'meterRemove'; id: number }
  | { op: 'modeSave'; mode: ModeDef }
  | { op: 'modeRemove'; id: string }
  | { op: 'modeStart'; id: string; minutes?: number }
  | { op: 'modePause' }
  | { op: 'modeResume' }
  | { op: 'modeAdd'; minutes: number }
  | { op: 'modeStop' }
  | { op: 'modeReopen' }
  | { op: 'focusStart' }
  | { op: 'focusStop' };

export interface AppUsage {
  name: string;
  ramMb: number;
}

export interface SystemLoad {
  cpu: number;
  ramUsedGb: number;
  ramTotalGb: number;
  gpu: number | null;
  topApps: AppUsage[];
  demo: boolean;
}

/** Pil (Rust power.rs); pili olmayan bilgisayarda hiç gelmez. */
export interface Battery {
  percent: number;
  plugged: boolean;
  charging: boolean;
  saver: boolean;
  /** Windows'un tahmini (yalnız pilden çalışırken). */
  minutesLeft: number | null;
}

export type ShortcutAction = 'toggle' | 'approve' | 'deny' | 'mute' | 'write' | 'approval' | 'terminal' | 'stop' | 'search' | 'tabs' | 'ask' | 'widgets' | 'ring' | 'profiles';

/** Ses çalınan olaylar (Rust sound.rs Cue ile aynı). */
export type SoundCue = 'attention' | 'done' | 'error' | 'timer' | 'hello';

export interface Sounds {
  /** zody: kendi setimiz · windows: kullanıcının Windows ses düzeni. */
  pack: 'zody' | 'windows';
  attention: boolean;
  done: boolean;
  error: boolean;
  timer: boolean;
  hello: boolean;
  /** Windows "Rahatsız etme" açıkken hiç ses çalınmaz. */
  respectQuiet: boolean;
  /** Yüklenen sesler: olay → özgün dosya adı. */
  custom: Partial<Record<SoundCue, string>>;
}

export type ScreenMode = 'primary' | 'fixed' | 'cursor';

/** Ayarlar → Ada → "Hangi ekranda" listesindeki bir ekran (island_screens). */
export interface Screen {
  id: string;
  /** "Ekran 2 · 2560×1440 · %150" */
  label: string;
  primary: boolean;
}

/** Ses göstergesi olayı (`volume://osd`, osd.rs Osd ile aynı). */
export interface VolumeOsd {
  /** 0–100 */
  level: number;
  muted: boolean;
}

/** G12: Tam (yay, kademeli belirme), Az (kısa ve taşmasız geçişler), Kapalı (geçiş yok). */
export type MotionLevel = 'full' | 'less' | 'off';

/** Karşılama Ekranı parçası, dizilişi ve ayarı (lib/home.ts; Rust `HomePrefs`). */
export type HomePiece = 'music' | 'day' | 'weather' | 'water' | 'ai' | 'limit';
export type HomePreset = 'daily' | 'work';
export interface HomePrefs {
  preset: HomePreset;
  daily: HomePiece[];
  work: HomePiece[];
}

/** Yapılacaklar modülü açık mı. Bugün'den ayrılmadan önceki ayarda alan yok: o zaman Bugün'ün hâli geçerli. */
export const todosOn = (m: Pick<Settings['modules'], 'today' | 'todos'>): boolean => m.todos ?? m.today;
/** İş listesi adada kullanılıyor mu: kendi sekmesinde ya da Bugün'ün içinde. Yapılacaklar'ı kapatmak yalnız ayrı sekmeyi kaldırır. */
export const todoListOn = (m: Pick<Settings['modules'], 'today' | 'todos'>): boolean => m.today || todosOn(m);
/** Zodymetre modülü açık mı; alan yoksa aynı kural. */
export const metersOn = (m: Pick<Settings['modules'], 'today' | 'meters'>): boolean => m.meters ?? m.today;
export const pinsOn = (m: Pick<Settings['modules'], 'pins'>): boolean => m.pins ?? true;

export interface Settings {
  version: 1;
  /** Arayüz dili: 'auto' (Windows ile aynı) ya da lib/i18n LANGS kimliği. Eski dosyada yoksa Türkçe. */
  language?: string;
  modules: {
    agents: boolean; music: boolean; system: boolean; today: boolean; modes: boolean; agenda: boolean; brain?: boolean; phone?: boolean;
    /** Yapılacaklar; Bugün'den ayrı açılıp kapanır. Eski ayarda yok: Bugün ne ise o (`todosOn` ile oku). */
    todos?: boolean;
    /** Zodymetre; Bugün'den ayrı. Eski ayarda yok: Bugün ne ise o (`metersOn` ile oku). */
    meters?: boolean;
    /** Modüllerin widget'ları; adada kapanınca açık kalır. Eski ayarda yok: modülün hâli (parts.ts `widgetOn` ile oku). */
    todosWidget?: boolean; metersWidget?: boolean; musicWidget?: boolean; systemWidget?: boolean; agendaWidget?: boolean;
    agentsWidget?: boolean; waterWidget?: boolean; weatherWidget?: boolean; githubWidget?: boolean; usageWidget?: boolean;
    /** Sabitlenen uygulamalar adada (sekmesi ve üst çubuktaki simgeler); yoksa açık. Liste (`apps`) ve Dock etkilenmez. */
    pins?: boolean;
    /** T1: "AI kullanmıyorum" (lib/modules.ts setNoAi). Açıkken AI modülleri kapalı ve kilitli. */
    noAi?: boolean;
    /** T1: "AI kullanmıyorum" açılmadan önce açık olan AI modülleri; anahtar geri alınınca bunlar açılır. */
    aiRestore?: string[];
    /** T1: Modüller sayfasındaki sıra (modül kimlikleri); Sekmeler teması (T2) sekme sırasını buradan alır. */
    order?: string[];
  };
  island: {
    hoverDelayMs: number;
    reduceMotion: boolean;
    /** Animasyon düzeyi (G12). 'off' ile reduceMotion hep birliktedir; eski dosyalarda yoksa 'full'. */
    motion?: MotionLevel;
    sound: boolean;
    flash: boolean;
    hover: 'auto' | 'ai' | 'last';
    /** Üzerine gelince mini açılmadan önce maskot kafasını çıkarıp selam verir (peek). */
    peek: boolean;
    /** Açılış: hover = üzerine gelince mini; click = üzerine gelince yalnız Zody, tıkla mini, bir tık daha ayrıntı. */
    reveal: 'hover' | 'click';
    /** Uygulama açılınca kısa selam. */
    greet: boolean;
    /** Tanıtım turu görüldü; false: bir sonraki açılışta (ya da hemen) tur gösterilir. */
    welcomed: boolean;
    /** En son açılışta görülen sürüm; güncelleme sonrası tek seferlik not için ('' = ilk açılış). */
    lastSeenVersion: string;
    /** Kokpit'in günlük selam ekranının en son gösterildiği yerel gün ('2026-12-05'; K5). '' = hiç. */
    greetDay: string;
    /** Güncelleyene bir kez sorulan kış daveti (lib/winter.ts): 'due' sorulacak, 'done' bitti. */
    winterAsk: '' | 'due' | 'done';
    /** Kokpit kurulum listesinin biten satırları (peek.ts SETUP_ROWS). */
    setup: SetupRow[];
    /** Kurulum listesi açıldı, henüz bitmedi: hapta mor nokta. */
    setupPending: boolean;
    /** Küçük görünümde simge çubuğunun boş yerine tıklayınca ayrıntı açılır. */
    barOpen: boolean;
    /** Müzik çalarken ses çubukları hareket eder; duraklatılınca düz durur. Eski dosyalarda yoksa açık. */
    eqAnim?: boolean;
    /** Mikrofon ve kamera noktası (src-tauri/src/privacy.rs). Eski dosyalarda yoksa açık. */
    privacyDot?: boolean;
    /** Hangi ekranda: birincil, seçilen ekran (yoksa birincil) ya da imlecin olduğu ekran. */
    screen: ScreenMode;
    /** Seçilen ekranın Windows aygıt adı (screen === 'fixed'). */
    screenId: string;
    /** Ada boyutu yüzdesi (src/lib/screen.ts SIZE aralığı). */
    size: number;
    /** Ses tuşlarında Zody göstergesi (Faz 10, src-tauri/src/osd.rs). Açıkken Windows'un ses penceresi çıkmaz. */
    volumeOsd: boolean;
  };
  sounds: Sounds;
  appearance: {
    theme: string;
    surface: string;
    /** K2'den beri tek görünüm: Rust her zaman 'new' yazar; alan eski dosyalarla uyum için duruyor. */
    look: 'classic' | 'new';
    /** Eski görünüm sorusu kalktı; her zaman true. */
    lookAsked: boolean;
    /** Tema (Faz 2b, K1): 'zody' üzerine gelince mini AI; 'clock' en solda Saat ana ekranı; 'cockpit' AI önde,
     *  sayfalar Kokpit · Bağlam · Medya · Gün · Araçlar · Zody (lib/groups.ts groupsFor); 'tabs' Sekmeler (varsayılan); 'sade' Sekmeler'in küçük, tek konulu hâli; 'pixel' Sekmeler düzeni, piksel çizim. */
    layout: Layout;
    /** Piksel temasının rengi (Görünüm › Renk): 'silver' Gümüş (varsayılan), 'candy' Şeker ya da 'winter' Kış. Yalnız o temada etkili. */
    pixelTone?: PixelToneId;
    /** Çember menünün görünümü; `same` seçili temaya uyar. */
    ringTheme?: RingThemeChoice;
    /** Kokpit selamındaki ad (K2: "İyi akşamlar"); boş: yalnız selam. En çok 24 karakter (Rust kırpar). */
    name: string;
    /** Ada zemini (Görünüm): true buzlu cam, false düz. Şimdilik yalnız camı olan temada (Sekmeler) etkili. */
    glass: boolean;
    /** Bir kerelik Sekmeler geçişi yapıldı (Rust `migrate_tabs`); arayüz yalnız taşır, değiştirmez. */
    tabsMigrated?: boolean;
    /** Sekmeler teması › Açılış ekranı (Görünüm): ilk sekme 'ai' AI Yöneticisi (ayrıntı, varsayılan) ya da 'welcome'
     *  Karşılama Ekranı (Zody'li mini sahne; tıklayınca ayrıntı). Diğer temalarda kullanılmaz. */
    tabsHome?: 'ai' | 'welcome';
    /** Tatlı Zody'ler: her AI ve servis kendi karakteriyle çizilir (mascot/characters.ts). Varsayılan kapalı: bugünkü Zody. */
    cuteZody?: boolean;
    /** Karşılama Ekranı'nın parçaları (lib/home.ts): seçili diziliş ve iki dizilişin parçaları, sırayla. */
    home?: HomePrefs;
  };
  /** "Ctrl+Alt+Z" biçiminde; boş: kapalı. */
  shortcuts: Record<ShortcutAction, string>;
  /** Tek tek açılıp kapanan özellikler; kapalı özellik veri okumaz, ekranda yer kaplamaz. */
  features: Features;
  /** Yerel Git'in bakacağı klasörler (kendisi depo ya da 2 kat altında depolar). */
  git: { folders: string[] };
  /** Sekme çubuğunun sağındaki uygulama kısayolları (en çok MAX_APPS; Rust apps.rs). */
  apps: AppShortcut[];
  /** Saat ana ekranı (Faz 3): kartlar, büyük saat, not. Rust ClockPrefs. */
  clock: ClockPrefs;
  /** Canlı çentik (Faz 4, Ayarlar › Bildirimler › Çentik). Rust NotchPrefs. */
  notch: NotchPrefs;
  /** Windows bildirimleri Ada'da (Ayarlar › Bildirimler): varsayılan kapalı, uygulamalar tek tek seçilir. Rust WinNotePrefs. */
  winNotes?: WinNotePrefs;
  /** Adada Discord ve WhatsApp mesaj kartları: varsayılan kapalı. Rust MessagePrefs. */
  messages?: MessagePrefs;
  /** Adada Discord ve WhatsApp aramaları: varsayılan kapalı. Rust CallPrefs. */
  calls?: CallPrefs;
  /** Zody asistanı (Faz 12, Deneysel): model seçimi. */
  brain?: { model: 'auto' | 'fast' | 'long'; access?: 'closed' | 'low' | 'mid'; /** Dosya kopyalama/taşıma için izinli klasörler (Faz 13b). */ allowedFolders?: string[]; /** Uygulama açarken onay kartını atla (varsayılan kapalı = kartlı). */ appOpenNoConfirm?: boolean; /** J3: Zody işleri GitHub okuyabilir (yalnız kendi komutu değiştirir). */ githubJobs?: boolean; /** N1: Zody'nin nöbeti (yalnız kendi komutu değiştirir). */ autoWatch?: boolean };
  /** Telefon dosya aktarımı (G8a): tek dosyanın en büyük boyutu (MB). */
  phoneFiles?: { maxMb: number };
  /** Faz 5 F3: izlenen siteler (en çok 5; yalnız features.siteWatch açıkken yoklanır). */
  sites?: { urls: string[] };
  /** Z7: iki hesabın limit kartları: adlar ve 2. hesabın AI aracı klasörü (boş: en son görülen diğer hesap). */
  limits?: { first: string; second: string; secondDir: string };
  /** Başlat menüsü (Rust start::StartPrefs): varsayılan kapalı; görünüm 'island' Alttan ada ya da 'band' Bant. */
  start?: {
    enabled: boolean;
    look: 'island' | 'band';
    /** Sabitlenen uygulamalar, sırasıyla; null: hiç seçilmedi (ilk açılışta önerilenler konur). Yalnız menünün komutu yazar. */
    pins?: { id: string; name: string }[] | null;
    /** Projeyle birlikte açılacak uygulamalar. Yalnız menünün komutu yazar. */
    projects?: { project: string; apps: { id: string; name: string }[] }[];
    /** Widget'lar (Rust start/tiles.rs): alan başına sıra ve boy; null: hiç düzenlenmedi. Yalnız menünün komutu yazar. */
    widgets?: StartWidgets;
  };
}

/** Fare çentiğe gelince: 'peek' bir tık büyüyüp ayrıntıyı yazar (ara boy), 'open' ilgili sekmeyi açar,
 * 'click' yalnız tıklayınca açar, 'mini' hap mini pencereye dönüşür (Faz 9; Mini AI/Oynatıcı/Kronometre). */
export type NotchHover = 'peek' | 'open' | 'click' | 'mini';

/** Seçilen uygulama: Windows kimliği (AUMID) ve listede görünen adı. */
export interface NoteApp {
  id: string;
  name: string;
}

/** Başlat menüsünün bir karosu: S 1x1, M 2x1, L 2x2. */
export interface StartTile {
  id: 'sessions' | 'limit' | 'usage' | 'changes' | 'calendar' | 'todos' | 'timer' | 'music' | 'weather' | 'system' | 'note' | 'clock';
  size: 'S' | 'M' | 'L';
}

export interface StartWidgets {
  /** Alttan adanın alanı. */
  island: StartTile[] | null;
  /** Bandın iki kenarı. */
  left: StartTile[] | null;
  right: StartTile[] | null;
  /** "Boş kalsın": boş alan öneri göstermez. */
  hidden: boolean;
}

export interface CallPrefs {
  on: boolean;
  discord: boolean;
  whatsapp: boolean;
}

/** Mesaj kartı çıkan uygulamalar (Rust MsgApp). */
export type MsgApp = 'discord' | 'whatsapp';

export interface MessagePrefs {
  on: boolean;
  discord: boolean;
  whatsapp: boolean;
  /** Kartta yalnız ad yazar. */
  hideText: boolean;
}

export interface WinNotePrefs {
  on: boolean;
  apps: NoteApp[];
}

export interface NotchPrefs {
  /** Ada kapalıyken süren etkinlikler (Zodymetre, AI çalışıyor, müzik) çentikte kalıcı görünür;
   * false: yalnız olay olunca (onay, bitti, Bitiş…). */
  live: boolean;
  hover: NotchHover;
  /** Hangi süren etkinlikler çentikte görünsün. */
  timer: boolean;
  /** Açık mod (Faz 5a). */
  mode: boolean;
  ai: boolean;
  music: boolean;
  /** 'mini' kipinde hangi haplar mini pencere açar (Faz 9); kapalı olan ara boyda kalır. */
  miniAi: boolean;
  miniMusic: boolean;
  miniTimer: boolean;
  /** Minimal mod: çentik yalnız Zody (gözler durum, yanlarda müzik ve sayaç çentiği; island/parts/NotchMinimal). */
  minimal: boolean;
}

export interface ClockPrefs {
  /** Seçilen kartlar, gösterim sırasıyla (en çok MAX_CARDS; lib/clock-cards.ts). */
  cards: string[];
  /** Büyük saat görünsün mü; kapalıysa kartlar bütün genişliği kullanır. */
  showTime: boolean;
  /** Not kartının metni. */
  note: string;
}

/** Tema = düzen (Görünüm); kayıt ve özellikler lib/theme.ts THEME_DEFS. */
export type Layout = 'zody' | 'clock' | 'cockpit' | 'tabs' | 'sade' | 'pixel';
/** Piksel temasının renkleri (lib/pixel.ts PIXEL_TONES; Rust `PIXEL_TONES` ile aynı). */
export type PixelToneId = 'silver' | 'candy' | 'winter';
export type RingThemeChoice = 'same' | 'kara' | 'piksel';

/** Sekme çubuğundaki uygulama kısayolu. `target`: .exe/.lnk yolu ya da http(s) adresi. */
export interface AppShortcut {
  id: string;
  name: string;
  target: string;
}

/** Rust apps.rs MAX_APPS ile aynı. */
export const MAX_APPS = 12;

export interface Features {
  /** Onay/soru ya da yanıt `waitAlertMin` dakikadır bekliyorsa bir kez hatırlat. */
  waitAlert: boolean;
  waitAlertMin: 5 | 10 | 20;
  /** "Bitti" bildiriminde tur süresi ve değişen dosya sayısı. */
  doneSummary: boolean;
  /** Z8: bildirim başlıkları Zody'nin sıcak cümleleriyle. */
  warmNotices: boolean;
  /** Z8: Zody'den küçük dürtmeler; en çok nudgeEveryMin'de bir, 23–09 ve tam ekranda hiç. */
  nudges: boolean;
  nudgeEveryMin: 60 | 120 | 240;
  /** Bilgisayar ekranında pil (yalnız pili olan bilgisayarda). */
  battery: boolean;
  /** Şarja takılınca/çıkınca ve pil azalınca çentik bildirimi. */
  batteryAlerts: boolean;
  /** Şarj anı: kablo takılınca/çıkınca ve dolunca çentik kısa bir an yıldırım, yüzde ve saat olur (dizüstü). */
  chargeMoment: boolean;
  /** Uyanık tut: AI çalışırken bilgisayar kendiliğinden uyumaz; iş bitince serbest. */
  keepAwake: boolean;
  /** Uyanık tut pildeyken de geçerli; %20'de ve pil tasarrufunda devreden çıkar. */
  keepAwakeBattery: boolean;
  /** Yeni görünümde müzik kartı kapağın baskın rengini alır (kapak değişince bir kez hesaplanır). */
  coverTint: boolean;
  /** Zamanlayıcıda odak döngüsü: 25 dk odak, 5 dk mola; dördüncü odaktan sonra 15 dk uzun mola. */
  focus: boolean;
  /** AI aracı plan modunda planını sunduğunda planı adada okuyup onaylama. */
  planReview: boolean;
  /** L1: plan limitine takılan oturum limit yenilenince: kapalı, sor ya da kendiliğinden devam (sınırlı). */
  limitResume: 'off' | 'ask' | 'auto';
  /** AI aracı kullanım ve tahmini maliyet özeti (yerel kayıtlardan). */
  usage: boolean;
  /** Pazartesi geçen haftanın özetini çentikte bir kez göster. */
  weeklyRecap: boolean;
  /** Adaya bırakılan dosyalar rafta durur, oradan başka uygulamaya sürüklenir (yalnız yolları tutulur). */
  shelf: boolean;
  /** Çalışan ajana not bırakma (tur biterken ya da araya girerek). */
  agentNotes: boolean;
  /** Ayrıntıda model ve bağlam doluluğu (oturum kaydının sonundan okunur). */
  agentContext: boolean;
  /** Ajan aynı komutu tekrar tekrar deniyorsa uyarı şeridi. */
  loopAlert: boolean;
  /** Mini adada yazma sahnesi (✎ ve kısayol); "Ajana not" buraya taşınır. Yalnız Yeni görünümde. */
  writeScene: boolean;
  /** Yazma sahnesinden yeni AI aracı görevi ve kapanmış oturuma devam. */
  newTask: boolean;
  /** Onay/soru kartında "Sonra ⌄": kart cevaplanmadan katlanır. Yalnız Yeni görünümde. */
  foldCard: boolean;
  /** AI ayrıntısında AI aracı plan limiti hapı (AI aracı durum satırı köprüsünden). */
  planLimit: boolean;
  /** "Onaya git" ve "Terminale git" kısayolları. Yalnız Yeni görünümde. */
  jumpKeys: boolean;
  /** F6 arama çubuğu (hesap, uygulamalar, Zodyvel ayarları, web; Tab ile Zody). Kapalıyken kısayol kaydedilmez. */
  quickSearch: boolean;
  /** Rafta dosyaya "AI aracına sor": yazma sahnesi o dosya ekli açılır. Yalnız Yeni görünümde. */
  shelfAsk: boolean;
  /** Kaynaklar (ana anahtar): AI sekmesi Yeni görünümde "Kaynaklar" olur; Mail ve GitHub adada. */
  sources: boolean;
  /** Kaynak: Gmail (IMAP, uygulama şifresi Windows Kimlik Bilgisi Yöneticisi'nde). */
  sourceMail: boolean;
  /** Kaynak: GitHub (klasik token Windows Kimlik Bilgisi Yöneticisi'nde). */
  sourceGithub: boolean;
  /** GitHub › "Depolarım": bilgisayardaki depolarda değişiklikler, adadan commit ve push (onaylı). */
  localGit: boolean;
  /** Ada açılırken en son etkinlik olan bölüm seçilir (bekleyen onay her zaman önce). */
  recentTab: boolean;
  /** Üst çubukta Zody sekmesi: Zody ile yazışarak komut (kural tabanlı, model yok). Yalnız Yeni görünümde. */
  zodyChat: boolean;
  /** Faz 5 F4: Gün sekmesinde sabah notu (06:00–11:00, şablon; yapay zekâ yok). */
  morningNote: boolean;
  /** Faz 5 F2: dosya değiştiren tur bitince sonuç çentikte Uygula/Vazgeç'e kadar bekler. */
  resultHold: boolean;
  /** Faz 5 F3: site izleme (5 dk'da bir HEAD; düşünce kısa kırmızı + bildirim). */
  siteWatch: boolean;
  /** Faz 5 F5: adaya sürüklenen dosya bir oturuma bırakılınca yalnız yolu yazma sahnesine eklenir (Enter yok). */
  fileDrop: boolean;
  /** G5: ada açıkken başka bir oturum bitince/hata verince 2 sn o oturumun adı ve rengi görünür. */
  otherGlance: boolean;
  /** Kokpit "Dünden kalan": biten son turların küçük kaydı diske (agents/recall.rs). Kapatılınca dosya silinir. */
  recall: boolean;
  /** Karşılamada mini menü: Zody temasında üzerine gelince ilk ekran küçük Kaynaklar menüsü (solda öne çıkan,
   *  sağda Mail/GitHub ve oturum karoları, her oturumun kendi Dots'u). Onay ve uzaktan sahnesi aynen kalır. */
  miniMenu: boolean;
  /** L1: Müzik ayrıntısında senkron şarkı sözleri (LRCLIB). Varsayılan kapalı; açıkken ağa yalnız şarkı adı, sanatçı ve süre gider. */
  lyrics: boolean;
  /** "Zody'ye sor" mini çubuğu: kısayolla ada açılmadan tek satır. Kapalıyken kısayol ve pencere yok. */
  askBar: boolean;
  /** Çember menü: kısayolla imlecin yerinde açılan dilimli yuvarlak. Varsayılan kapalı; kapalıyken kısayol ve pencere yok. */
  ringMenu: boolean;
  /** Su ve mola modülü: hedef su saatlerine yayılır, geride kalınca en çok waterEveryMin'de bir hatırlatılır (tam ekran ve
   * rahatsız etmede hiç); çentikte "İçtim" ile bardak sayılır (Rust water.rs, DPAPI). Kapalıyken zamanlama yok. */
  water: boolean;
  waterEveryMin: 60 | 90 | 120;
  /** Günlük hedef bardak (4–16). */
  waterGoal: number;
  /** Su saatleri (5–14 ve 18–24): hedef bu aralığa yayılır, dışında hatırlatma gelmez. */
  waterFrom: number;
  waterTo: number;
  /** Masaüstü widget'ları (W1): tek şeffaf pencere masaüstü katmanında; varsayılan kapalı, kapalıyken pencere yok. */
  widgets: boolean;
  /** Widget çentiği: ekran kenarında hep görünen çıkıntı; üzerine gidince çekmece o kenardan açılır. */
  widgetsEdge: boolean;
  /** Çentik ve çekmecenin kenarı. */
  notchSide: 'left' | 'right';
  /** İnce siyah çıkıntı ya da simge ve sayılar. */
  notchStyle: 'slim' | 'shortcuts';
  /** Çentiğin ortasının yüksekliği, ekranın yüzdesi (0 üst); çentik sürüklenince de değişir. */
  notchY: number;
  /** Hava durumu widget'ı (W6): Open-Meteo'ya giden tek bilinçli dış istek. Varsayılan kapalı. */
  widgetWeather: boolean;
  /** Seçilen yer ("Ankara, Türkiye"); yalnız `weather_set_city` komutu yazar (koordinatı da o çözer). */
  weatherCity: string;
  weatherLat: number;
  weatherLon: number;
  /** Hangi widget'lar, hangi sırayla (W7). */
  widgetList: string[];
  /** Masaüstündeki yer ve boyutlar; yeri olmayan widget boş yere kendiliğinden konur (widgets/layout.ts). */
  widgetPlaces: WidgetPlace[];
  /** Widget görünümü: ada tarzı (varsayılan) ya da her widget kendi renginde. Dock karoları da uyar. */
  widgetLook: WidgetLook;
  /** Yer tektir: true masaüstünde sabit, false kenardaki çentikte. `widgetsDrawer` hep tersidir (Rust `sanitized`). */
  widgetsDesktop: boolean;
  widgetsDrawer: boolean;
  /** Kenar çentiği bütün uygulamaların üstünde mi, yalnız ekranda açık uygulama penceresi yokken mi görünsün. */
  drawerScope: 'everywhere' | 'desktop';
  /** Çentikte ne açılır: widget çekmecesi, AI geçişi ya da bilgisayar görünümü. Kısayol hep widget çekmecesini açar. */
  drawerKind: DrawerKind;
  /** AI geçişinde halkaların ortası. Logosuz derlemede Rust hep 'zody' yapar (`DrawerView.logo`). */
  railFace: 'zody' | 'logo';
  /** AI geçişinde hangi halkalar, hangi sırayla (widgets/rail/ai.ts). */
  railAi: RailRing[];
  /** Bilgisayar görünümünde halkaların ortası: simge (derece altta) ya da derece. */
  railSystemFace: 'icon' | 'temp';
  /** Bilgisayar görünümünde hangi halkalar, hangi sırayla (widgets/rail/system.ts). */
  railSystem: RailRing[];
  /** Gösterge widget'larında halkaların ortası; raydan bağımsız, masaüstü ve çekmecede ortak. */
  gaugesFace: 'icon' | 'temp';
  /** "Göstergeler" kartında hangi halkalar, hangi sırayla (widgets/gauges.ts). */
  gauges: RailRing[];
  /** Çekmecenin kendi listesi ve yerleşimi; masaüstündekinden bağımsız (widgets/drawer-layout.ts). */
  drawerList: string[];
  drawerPlaces: WidgetPlace[];
}

export type WidgetLook = 'island' | 'black' | 'color';
/** Rust `widgets/kind.rs` `Kind`. */
export type DrawerKind = 'widgets' | 'ai' | 'system';
/** Çentikteki rayın bir halkası; sırası listedeki yeridir (Rust `widgets/rings.rs` `Ring`). */
export interface RailRing {
  id: string;
  on: boolean;
}

/** Bir widget'ın masaüstündeki yeri: ekranının sol üstüne göre mantıksal piksel (Rust widgets/place.rs `Place`). */
export interface WidgetPlace {
  id: string;
  /** Windows'un ekran adı; o ekran takılı değilse widget birincil ekranda gösterilir, kayıt silinmez. */
  screen: string;
  x: number;
  y: number;
  w: number;
  h: number;
  /** Yerin ait olduğu ekran düzeni (widgets/layout.ts `setupOf`); her düzenin yerleri ayrıdır. Eski kayıtta yok. */
  setup?: string;
  /** Sabitlendi: düzenlerken taşınmaz ve boyutlanmaz, "Yeniden diz" ona dokunmaz. */
  pinned?: boolean;
}

/** Kokpit kurulum listesinin satırları. */
export type SetupRow = 'name' | 'agents' | 'practice' | 'reveal';

/** "Dünden kalan" kaydı (Rust agents/recall.rs Recall). */
export interface Recall {
  session: string;
  name: string;
  folder: string;
  text: string;
  status: 'done' | 'error';
  at: number;
}

/** Dosya rafındaki bir öğe (Rust shelf/list.rs Item). */
export interface ShelfItem {
  id: number;
  path: string;
  name: string;
  dir: boolean;
  /** G8a: telefondan geldi ("Telefondan" etiketi). */
  fromPhone?: boolean;
}

/** G8a: telefon dosya aktarımının anlık durumu (Rust phone://xfer). */
export interface PhoneXfer {
  id: string;
  device: string;
  dir: 'in' | 'out';
  name: string;
  size: number;
  done: number;
  state: 'offered' | 'running' | 'done' | 'cancelled' | 'failed';
  why?: string | null;
  sha: string;
}

/** Dosya rafı (Rust shelf.json); en yeni başta. */
export interface ShelfData {
  items: ShelfItem[];
  nextId: number;
}

/** Adaya dosya sürükleniyor (`shelf://drag`): enter rafı açar, drop ekler, send bir AI oturumuna gönderir
 * (sonucu `shelf://sent`), leave kapatır. */
export interface ShelfDrag {
  kind: 'enter' | 'drop' | 'send' | 'leave';
  count: number;
}

/** Raftan AI oturumuna gönderimin sonucu (`shelf://sent`, `shelf_send`). */
export interface ShelfSent {
  session: string;
  /** attached: göreve eklendi · copied: yol panoya kopyalandı. */
  how: 'attached' | 'copied';
  /** Oturumun penceresi öne geldi. */
  focused: boolean;
  count: number;
  name: string;
  error?: string;
}

/** off: atanmamış · ok: hazır · conflict: başka bir uygulama aynı birleşimi kullanıyor. */
export type ShortcutStatus = 'off' | 'ok' | 'conflict';

export interface Autostart {
  enabled: boolean;
  disabledBySystem: boolean;
  otherPath: string | null;
  available: boolean;
}

export type ZodyMood = 'idle' | 'working' | 'attention' | 'done' | 'error' | 'music' | 'sleep';


export const defaultSettings: Settings = {
  version: 1,
  modules: { agents: true, music: true, system: true, today: true, modes: true, agenda: true, brain: false, phone: false, noAi: false, aiRestore: [], order: [] },
  island: { hoverDelayMs: 140, reduceMotion: false, motion: 'full', sound: true, flash: true, hover: 'auto', peek: true, reveal: 'hover', greet: true, welcomed: false, lastSeenVersion: '', greetDay: '', winterAsk: '', setup: [], setupPending: false, barOpen: true, screen: 'primary', screenId: '', size: 100, volumeOsd: false, eqAnim: true, privacyDot: true },
  sounds: { pack: 'zody', attention: true, done: true, error: true, timer: true, hello: false, respectQuiet: true, custom: {} },
  appearance: { theme: 'gece', surface: 'siyah', look: 'new', lookAsked: true, layout: 'tabs', name: '', glass: true, tabsMigrated: true, tabsHome: 'ai', cuteZody: false, pixelTone: 'silver', ringTheme: 'same', home: { preset: 'daily', daily: ['music', 'day', 'weather', 'water'], work: ['ai', 'day', 'limit', 'music'] } },
  shortcuts: { toggle: 'Ctrl+Alt+Z', approve: 'Ctrl+Alt+Enter', deny: 'Ctrl+Alt+Backspace', mute: 'Ctrl+Alt+M', write: 'Ctrl+Alt+Y', approval: 'Ctrl+Alt+O', terminal: 'Ctrl+Alt+T', stop: 'Ctrl+Alt+X', search: 'Ctrl+Shift+Space', tabs: 'Ctrl+Tab', ask: 'Ctrl+Alt+A', widgets: 'Ctrl+Alt+W', ring: 'Alt+Q', profiles: 'Ctrl+Alt+P' },
  features: defaultFeatures(),
  git: { folders: [] },
  apps: [],
  clock: { cards: ['music', 'ai', 'agenda', 'shelf'], showTime: true, note: '' },
  notch: { live: true, hover: 'peek', timer: true, mode: true, ai: true, music: true, miniAi: true, miniMusic: true, miniTimer: true, minimal: false },
  winNotes: { on: false, apps: [] },
  messages: { on: false, discord: true, whatsapp: true, hideText: false },
  calls: { on: false, discord: true, whatsapp: true },
  phoneFiles: { maxMb: 200 },
  sites: { urls: [] },
  limits: { first: '', second: '', secondDir: '' },
  start: { enabled: false, look: 'island', pins: null },
};

/** Özelliklerin varsayılanı (Rust Features::default ile aynı); "Varsayılana dön" bunu kullanır. */
export function defaultFeatures(): Features {
  return {
    waitAlert: false,
    waitAlertMin: 10,
    doneSummary: true,
    warmNotices: true,
    nudges: true,
    nudgeEveryMin: 60,
    battery: true,
    batteryAlerts: true,
    chargeMoment: true,
    keepAwake: true,
    keepAwakeBattery: false,
    coverTint: true,
    focus: true,
    planReview: true,
    limitResume: 'ask',
    usage: true,
    weeklyRecap: false,
    shelf: true,
    agentNotes: true,
    agentContext: true,
    loopAlert: true,
    writeScene: true,
    newTask: true,
    foldCard: true,
    planLimit: false,
    jumpKeys: true,
    quickSearch: false,
    shelfAsk: true,
    sources: false,
    sourceMail: false,
    sourceGithub: false,
    localGit: false,
    recentTab: false,
    zodyChat: true,
    morningNote: true,
    resultHold: false,
    siteWatch: false,
    fileDrop: false,
    otherGlance: true,
    recall: true,
    miniMenu: false,
    lyrics: false,
    askBar: true,
    ringMenu: false,
    water: true,
    waterEveryMin: 60,
    waterGoal: 8,
    waterFrom: 9,
    waterTo: 21,
    widgets: false,
    widgetsEdge: true,
    notchSide: 'right',
    notchStyle: 'slim',
    notchY: 46,
    widgetWeather: false,
    weatherCity: '',
    weatherLat: 0,
    weatherLon: 0,
    widgetList: ['ai', 'limit', 'clock', 'todos', 'music', 'timer', 'note', 'system', 'github', 'weather', 'calendar', 'water'],
    widgetPlaces: [],
    widgetLook: 'island',
    widgetsDesktop: true,
    widgetsDrawer: false,
    drawerScope: 'everywhere',
    drawerKind: 'widgets',
    railFace: 'zody',
    railAi: ['claude1', 'claude2', 'codex'].map(id => ({ id, on: true })),
    railSystemFace: 'icon',
    railSystem: ['cpu', 'gpu', 'ram'].map(id => ({ id, on: true })),
    gaugesFace: 'icon',
    gauges: ['cpu', 'gpu', 'ram', 'claude1', 'claude2', 'codex'].map((id, i) => ({ id, on: i < 4 })),
    drawerList: ['ai', 'limit', 'clock', 'todos', 'music', 'timer', 'note', 'system', 'github', 'weather', 'calendar', 'water'],
    drawerPlaces: [],
  };
}
