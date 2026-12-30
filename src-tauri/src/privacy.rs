//! Mikrofon ve kamera noktası (Ayarlar › Ada; varsayılan açık): hangi uygulama şu an mikrofonu ya da kamerayı kullanıyor.
//!
//! - Yoklama yok. Tek iş parçacığı kanalda uyur; Windows bir değişiklik bildirince uyanır, fark varsa adaya
//!   `privacy://changed` gönderir. Ayar kapalıyken iş parçacığı, COM kaydı ve Media Foundation yok.
//! - Mikrofon: her etkin kayıt aygıtının ses oturumları (`IAudioSessionManager2`); çalışan oturum = kullanım. Aygıt
//!   açılmaz, ses okunmaz.
//! - Kamera: `IMFSensorActivityMonitor`; Windows hangi sürecin görüntü aldığını söyler. Kamera açılmaz. İşlevler çalışırken
//!   yüklenir: Media Foundation'sız Windows'ta (N sürümleri) Zodyvel yine açılır.
//! - Kayıt defterindeki ConsentStore'a bakılmaz: yeni Windows 11 yapılarında kullanım sırasında yazılmıyor, çöken uygulamayı
//!   da açık gösteriyor.
//! - İki tüketicisi var: adadaki nokta ve arama izleyicisi (`calls`). İkisi de kapalıysa hiçbir şey çalışmaz; nokta
//!   kapalıyken kamera izlenmez ve adaya bir şey gitmez.
//! - Bir taraf çalışmazsa diğeri sürer; ayrıntılı kayda yalnız hata kodu yazılır. Uygulama adları ve kullanım yalnız bellekte
//!   ve ada penceresinde durur.

use std::collections::{BTreeSet, HashMap};
use std::ffi::c_void;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};

use serde::Serialize;
use tauri::{AppHandle, Emitter};
use windows::Win32::Foundation::{CloseHandle, E_POINTER, ERROR_INVALID_PARAMETER, HANDLE, HMODULE, INVALID_HANDLE_VALUE, PROPERTYKEY, S_OK};
use windows::Win32::Media::Audio::{
    AudioSessionDisconnectReason, AudioSessionState, AudioSessionStateActive, AudioSessionStateExpired, DEVICE_STATE, DEVICE_STATE_ACTIVE,
    EDataFlow, ERole, IAudioSessionControl, IAudioSessionControl2, IAudioSessionEvents, IAudioSessionEvents_Impl, IAudioSessionManager2,
    IAudioSessionNotification, IAudioSessionNotification_Impl, IMMDevice, IMMDeviceEnumerator, IMMNotificationClient,
    IMMNotificationClient_Impl, MMDeviceEnumerator, eCapture,
};
use windows::Win32::Media::MediaFoundation::{
    IMFSensorActivitiesReport, IMFSensorActivitiesReportCallback, IMFSensorActivitiesReportCallback_Impl, IMFSensorActivityMonitor,
    IMFSensorActivityReport, IMFShutdown, MF_VERSION, MFSTARTUP_NOSOCKET,
};
use windows::Win32::Storage::FileSystem::{GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW};
use windows::Win32::System::Com::{CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::LibraryLoader::{GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW};
use windows::Win32::System::Threading::{
    INFINITE, OpenProcess, PROCESS_SYNCHRONIZE, RegisterWaitForSingleObject, UnregisterWaitEx, WT_EXECUTEONLYONCE,
};
use windows::core::{BOOL, GUID, HRESULT, HSTRING, Interface, PCSTR, PCWSTR, Ref, implement, s, w};

use crate::debuglog;
use crate::dock::panels::clip;
use crate::win_notes::plain;

/// Ada penceresine giden olay (`Vec<Use>`; src/lib/privacy.ts PrivacyUse ile aynı).
pub const EVENT: &str = "privacy://changed";
const MAX_NAME: usize = 48;
/// Aygıt takılıp çıkarılınca art arda gelen bildirimler tek taramada toplanır.
const SETTLE: Duration = Duration::from_millis(250);
/// İzleme başladıktan sonra bu süre içinde bildirilen kamera kullanımı eskiden sürüyordur: başlangıcı bilinmez.
const CAMERA_FIRST: Duration = Duration::from_millis(1500);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Mic,
    Camera,
}

/// Bir uygulamanın süren kullanımı.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Use {
    #[serde(skip)]
    pid: u32,
    app: String,
    kind: Kind,
    /// Başladığı an (ms). İzleme başlamadan açıksa bilinmez: `null`.
    since: Option<u64>,
}

// ---------------------------------------------------------------------------------------------
// Saf mantık
// ---------------------------------------------------------------------------------------------

/// Süren kullanımlar, başlama sırasıyla.
#[derive(Default)]
struct Tracker {
    uses: Vec<Use>,
}

impl Tracker {
    /// `kind` türünü şu an kullanan süreçler. Süren kullanımın başlangıcı korunur; ad yalnız yeni süreç için sorulur.
    fn set(&mut self, kind: Kind, pids: &BTreeSet<u32>, since: Option<u64>, name: impl Fn(u32) -> String) {
        self.uses.retain(|u| u.kind != kind || pids.contains(&u.pid));
        for &pid in pids {
            if !self.uses.iter().any(|u| u.kind == kind && u.pid == pid) {
                self.uses.push(Use { pid, app: name(pid), kind, since });
            }
        }
    }

    fn pids(&self) -> BTreeSet<u32> {
        self.uses.iter().map(|u| u.pid).collect()
    }
}

/// Kamera başına görüntü alan süreçler. Bildirim yalnız adı geçen kameraları değiştirir.
#[derive(Default)]
struct Cameras(HashMap<String, BTreeSet<u32>>);

impl Cameras {
    fn report(&mut self, list: Vec<(String, BTreeSet<u32>)>) {
        for (camera, pids) in list {
            if pids.is_empty() {
                self.0.remove(&camera);
            } else {
                self.0.insert(camera, pids);
            }
        }
    }

    /// Süreç kapandı: Windows bildirmese de kullanımı biter.
    fn exited(&mut self, pid: u32) {
        self.0.retain(|_, pids| {
            pids.remove(&pid);
            !pids.is_empty()
        });
    }

    fn pids(&self) -> BTreeSet<u32> {
        self.0.values().flatten().copied().collect()
    }
}

/// Gösterilecek ad: dosya açıklaması, yoksa exe adı uzantısız. Metin dosyadan gelir, güvenilmez: gizli karakterler ayıklanır.
fn app_name(description: Option<&str>, path: &str) -> String {
    let described = description.map(plain).filter(|d| !d.is_empty());
    clip(&described.unwrap_or_else(|| crate::mixer::label(None, Some(file_name(path)).filter(|f| !f.is_empty()))), MAX_NAME)
}

fn file_name(path: &str) -> &str {
    path.rsplit(['\\', '/']).next().unwrap_or(path)
}

/// WebView2 başka uygulamanın içinde çalışır: adı o uygulamadan gelir. `procs`: süreç → (üst süreç, exe adı).
fn owner(pid: u32, procs: &HashMap<u32, (u32, String)>) -> u32 {
    let mut at = pid;
    for _ in 0..8 {
        match procs.get(&at) {
            Some((parent, exe)) if exe.eq_ignore_ascii_case(WEBVIEW) && procs.contains_key(parent) => at = *parent,
            _ => break,
        }
    }
    at
}

const WEBVIEW: &str = "msedgewebview2.exe";

// ---------------------------------------------------------------------------------------------
// Başlatma ve durdurma
// ---------------------------------------------------------------------------------------------

/// Oturum kontrolü iki MTA iş parçacığı arasında taşınır; Core Audio nesneleri buna izin verir.
struct Shared(IAudioSessionControl);
unsafe impl Send for Shared {}

enum Msg {
    /// Bir ses oturumunun durumu değişti.
    Audio,
    Session(Shared),
    /// Kayıt aygıtı takıldı, çıkarıldı ya da oturumu koptu.
    Devices,
    Camera(Vec<(String, BTreeSet<u32>)>),
    Exited(u32),
    /// Tüketiciler değişti.
    Wants(Wants),
    Stop,
}

/// Mikrofon ve kamera bilgisini kim istiyor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Wants {
    /// Adadaki nokta (Ayarlar › Ada).
    pub dot: bool,
    /// Arama izleyicisi (`calls`): yalnız mikrofon.
    pub calls: bool,
}

struct Running {
    run: u64,
    tx: Sender<Msg>,
    uses: Vec<Use>,
}

static RUNNING: Mutex<Option<Running>> = Mutex::new(None);
static RUNS: AtomicU64 = AtomicU64::new(0);

/// Ayara göre başlatır ya da durdurur; zaten doğru durumdaysa bir şey yapmaz.
pub fn configure(app: &AppHandle, wants: Wants) {
    if !wants.dot && !wants.calls {
        if stop() {
            send(app, &[]);
        }
        return;
    }
    let mut slot = RUNNING.lock().unwrap_or_else(|p| p.into_inner());
    if let Some(r) = slot.as_ref() {
        let _ = r.tx.send(Msg::Wants(wants));
        return;
    }
    let run = RUNS.fetch_add(1, Ordering::Relaxed) + 1;
    let (tx, rx) = mpsc::channel();
    let (handle, notify) = (app.clone(), tx.clone());
    let spawned = std::thread::Builder::new().name("zodyvel-gizlilik".into()).spawn(move || {
        let com = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok();
        watch(&handle, run, wants, &rx, &notify);
        if com {
            unsafe { CoUninitialize() };
        }
    });
    match spawned {
        Ok(_) => *slot = Some(Running { run, tx, uses: Vec::new() }),
        Err(_) => debuglog::line("gizlilik: izleme başlatılamadı"),
    }
}

/// Kayıtları bıraktırır; çalışıyorduysa `true`.
pub fn stop() -> bool {
    let taken = RUNNING.lock().unwrap_or_else(|p| p.into_inner()).take();
    taken.is_some_and(|r| r.tx.send(Msg::Stop).is_ok())
}

/// Ada açılırken: süren kullanımlar (olay sayfa yüklenmeden gelmiş olabilir).
#[tauri::command]
pub fn privacy_now() -> Vec<Use> {
    RUNNING.lock().unwrap_or_else(|p| p.into_inner()).as_ref().map(|r| r.uses.clone()).unwrap_or_default()
}

fn send(app: &AppHandle, uses: &[Use]) {
    let _ = app.emit_to(crate::island::LABEL, EVENT, uses);
}

/// Yalnız değişince ve bu izleme hâlâ geçerliyse gönderir (kapatılıp açılınca eskisi yenisini ezmesin).
fn publish(app: &AppHandle, run: u64, uses: &[Use]) {
    {
        let mut slot = RUNNING.lock().unwrap_or_else(|p| p.into_inner());
        let Some(r) = slot.as_mut().filter(|r| r.run == run) else { return };
        if r.uses == uses {
            return;
        }
        r.uses = uses.to_vec();
    }
    send(app, uses);
}

fn failed(what: &str, error: &windows::core::Error) {
    debuglog::line(format!("gizlilik: {what} izlenemedi 0x{:08x}", error.code().0));
}

fn watch(app: &AppHandle, run: u64, mut wants: Wants, rx: &Receiver<Msg>, tx: &Sender<Msg>) {
    let mut mic = Mic::start(tx).inspect_err(|e| failed("mikrofon", e)).ok();
    let open_camera = || Camera::start(tx).inspect_err(|e| failed("kamera", e)).ok();
    // Yalnız açık tutulur: bırakılınca bildirimler kesilir.
    let mut _camera = if wants.dot { open_camera() } else { None };
    let mut started = Instant::now();
    let mut cameras = Cameras::default();
    let mut tracker = Tracker::default();
    let mut exits: HashMap<u32, Option<ExitWait>> = HashMap::new();
    let mut rescan: Option<Instant> = None;
    // İlk turda duran kullanımlar okunur: başlangıçları bilinmez.
    let mut first = true;
    loop {
        if !first {
            let msg = match rescan {
                Some(at) => rx.recv_timeout(at.saturating_duration_since(Instant::now())),
                None => rx.recv().map_err(|_| RecvTimeoutError::Disconnected),
            };
            let mut next = match msg {
                Ok(msg) => Some(msg),
                Err(RecvTimeoutError::Timeout) => None,
                Err(RecvTimeoutError::Disconnected) => return,
            };
            while let Some(msg) = next {
                match msg {
                    Msg::Stop => return,
                    Msg::Audio => {}
                    Msg::Session(Shared(session)) => {
                        if let Some(mic) = &mut mic {
                            mic.add(&session);
                        }
                    }
                    Msg::Devices => rescan = Some(Instant::now() + SETTLE),
                    // Kapatılan kameradan kalan bildirim yok sayılır.
                    Msg::Camera(list) if wants.dot => cameras.report(list),
                    Msg::Camera(_) => {}
                    Msg::Wants(new) => {
                        if new.dot && !wants.dot {
                            started = Instant::now();
                            _camera = open_camera();
                        } else if !new.dot {
                            _camera = None;
                            cameras = Cameras::default();
                        }
                        wants = new;
                    }
                    Msg::Exited(pid) => {
                        exits.remove(&pid);
                        cameras.exited(pid);
                        if let Some(mic) = &mut mic {
                            mic.exited(pid);
                        }
                    }
                }
                next = rx.try_recv().ok();
            }
            if rescan.is_some_and(|at| at <= Instant::now()) {
                rescan = None;
                if let Some(mic) = &mut mic
                    && let Err(e) = mic.scan()
                {
                    failed("mikrofon", &e);
                }
            }
        }
        let now = crate::agents::now_ms();
        let mics = mic.as_mut().map(Mic::active).unwrap_or_default();
        tracker.set(Kind::Mic, &mics, (!first).then_some(now), name_of);
        tracker.set(Kind::Camera, &cameras.pids(), (started.elapsed() > CAMERA_FIRST).then_some(now), name_of);
        first = false;

        let pids = tracker.pids();
        exits.retain(|pid, _| pids.contains(pid));
        for pid in pids {
            exits.entry(pid).or_insert_with(|| ExitWait::new(pid, tx));
        }
        if wants.calls {
            crate::calls::mics(tracker.uses.iter().filter(|u| u.kind == Kind::Mic).map(|u| (u.pid, u.since)).collect());
        }
        publish(app, run, if wants.dot { &tracker.uses } else { &[] });
    }
}

// ---------------------------------------------------------------------------------------------
// Mikrofon
// ---------------------------------------------------------------------------------------------

struct Session {
    control: IAudioSessionControl2,
    pid: u32,
}

struct Mic {
    enumerator: IMMDeviceEnumerator,
    devices: IMMNotificationClient,
    created: IAudioSessionNotification,
    events: IAudioSessionEvents,
    /// Yönetici bırakılırsa "yeni oturum" bildirimi de kesilir.
    managers: Vec<IAudioSessionManager2>,
    sessions: Vec<Session>,
}

impl Mic {
    fn start(tx: &Sender<Msg>) -> windows::core::Result<Self> {
        let enumerator: IMMDeviceEnumerator = unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)? };
        let devices: IMMNotificationClient = DeviceWatch { tx: tx.clone() }.into();
        unsafe { enumerator.RegisterEndpointNotificationCallback(&devices)? };
        let mut mic = Mic {
            enumerator,
            devices,
            created: SessionWatch { tx: tx.clone() }.into(),
            events: StateWatch { tx: tx.clone() }.into(),
            managers: Vec::new(),
            sessions: Vec::new(),
        };
        mic.scan()?;
        Ok(mic)
    }

    /// Etkin kayıt aygıtlarına baştan kaydolur.
    fn scan(&mut self) -> windows::core::Result<()> {
        self.release();
        unsafe {
            let list = self.enumerator.EnumAudioEndpoints(eCapture, DEVICE_STATE_ACTIVE)?;
            for i in 0..list.GetCount()? {
                // Bir aygıt (ör. o an çıkarılan) okunamazsa diğerleri izlenir.
                if let Err(e) = list.Item(i).and_then(|device| self.join(&device)) {
                    failed("kayıt aygıtı", &e);
                }
            }
        }
        Ok(())
    }

    unsafe fn join(&mut self, device: &IMMDevice) -> windows::core::Result<()> {
        unsafe {
            let manager = device.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None)?;
            manager.RegisterSessionNotification(&self.created)?;
            self.managers.push(manager.clone());
            // Bildirimler ancak kayıttan sonra liste sayılınca gelmeye başlar.
            let list = manager.GetSessionEnumerator()?;
            for i in 0..list.GetCount()? {
                if let Ok(session) = list.GetSession(i) {
                    self.add(&session);
                }
            }
        }
        Ok(())
    }

    fn add(&mut self, session: &IAudioSessionControl) {
        unsafe {
            let Ok(control) = session.cast::<IAudioSessionControl2>() else { return };
            if control.IsSystemSoundsSession() == S_OK {
                return;
            }
            let pid = control.GetProcessId().unwrap_or(0);
            if pid == 0 {
                return;
            }
            if let Err(e) = control.RegisterAudioSessionNotification(&self.events) {
                return failed("ses oturumu", &e);
            }
            self.sessions.push(Session { control, pid });
        }
    }

    /// Şu an kayıt yapan süreçler; kapanmış oturumlar listeden düşer.
    fn active(&mut self) -> BTreeSet<u32> {
        let mut pids = BTreeSet::new();
        let events = &self.events;
        self.sessions.retain(|s| {
            let state = unsafe { s.control.GetState() };
            match state {
                Ok(state) if state != AudioSessionStateExpired => {
                    if state == AudioSessionStateActive {
                        pids.insert(s.pid);
                    }
                    true
                }
                _ => {
                    leave(s, events);
                    false
                }
            }
        });
        pids
    }

    fn exited(&mut self, pid: u32) {
        let events = &self.events;
        self.sessions.retain(|s| {
            if s.pid == pid {
                leave(s, events);
            }
            s.pid != pid
        });
    }

    fn release(&mut self) {
        for s in self.sessions.drain(..) {
            leave(&s, &self.events);
        }
        for manager in self.managers.drain(..) {
            let _ = unsafe { manager.UnregisterSessionNotification(&self.created) };
        }
    }
}

/// Kopmuş oturumda hata döner; kayıt zaten yoktur.
fn leave(session: &Session, events: &IAudioSessionEvents) {
    let _ = unsafe { session.control.UnregisterAudioSessionNotification(events) };
}

impl Drop for Mic {
    fn drop(&mut self) {
        self.release();
        let _ = unsafe { self.enumerator.UnregisterEndpointNotificationCallback(&self.devices) };
    }
}

// Geri çağrılar Core Audio'nun iş parçacığında gelir: yalnız kanala haber bırakır, hiçbir şeyi beklemez.

#[implement(IAudioSessionNotification)]
struct SessionWatch {
    tx: Sender<Msg>,
}

impl IAudioSessionNotification_Impl for SessionWatch_Impl {
    fn OnSessionCreated(&self, session: Ref<IAudioSessionControl>) -> windows::core::Result<()> {
        if let Some(session) = session.as_ref() {
            let _ = self.tx.send(Msg::Session(Shared(session.clone())));
        }
        Ok(())
    }
}

#[implement(IAudioSessionEvents)]
struct StateWatch {
    tx: Sender<Msg>,
}

impl IAudioSessionEvents_Impl for StateWatch_Impl {
    fn OnDisplayNameChanged(&self, _name: &PCWSTR, _context: *const GUID) -> windows::core::Result<()> {
        Ok(())
    }
    fn OnIconPathChanged(&self, _path: &PCWSTR, _context: *const GUID) -> windows::core::Result<()> {
        Ok(())
    }
    fn OnSimpleVolumeChanged(&self, _volume: f32, _mute: BOOL, _context: *const GUID) -> windows::core::Result<()> {
        Ok(())
    }
    fn OnChannelVolumeChanged(&self, _count: u32, _volumes: *const f32, _changed: u32, _context: *const GUID) -> windows::core::Result<()> {
        Ok(())
    }
    fn OnGroupingParamChanged(&self, _group: *const GUID, _context: *const GUID) -> windows::core::Result<()> {
        Ok(())
    }
    fn OnStateChanged(&self, _state: AudioSessionState) -> windows::core::Result<()> {
        let _ = self.tx.send(Msg::Audio);
        Ok(())
    }
    fn OnSessionDisconnected(&self, _reason: AudioSessionDisconnectReason) -> windows::core::Result<()> {
        let _ = self.tx.send(Msg::Devices);
        Ok(())
    }
}

#[implement(IMMNotificationClient)]
struct DeviceWatch {
    tx: Sender<Msg>,
}

impl IMMNotificationClient_Impl for DeviceWatch_Impl {
    fn OnDeviceStateChanged(&self, _id: &PCWSTR, _state: DEVICE_STATE) -> windows::core::Result<()> {
        let _ = self.tx.send(Msg::Devices);
        Ok(())
    }
    fn OnDeviceAdded(&self, _id: &PCWSTR) -> windows::core::Result<()> {
        let _ = self.tx.send(Msg::Devices);
        Ok(())
    }
    fn OnDeviceRemoved(&self, _id: &PCWSTR) -> windows::core::Result<()> {
        let _ = self.tx.send(Msg::Devices);
        Ok(())
    }
    fn OnDefaultDeviceChanged(&self, _flow: EDataFlow, _role: ERole, _id: &PCWSTR) -> windows::core::Result<()> {
        Ok(())
    }
    fn OnPropertyValueChanged(&self, _id: &PCWSTR, _key: &PROPERTYKEY) -> windows::core::Result<()> {
        Ok(())
    }
}

// ---------------------------------------------------------------------------------------------
// Kamera
// ---------------------------------------------------------------------------------------------

type CreateMonitor = unsafe extern "system" fn(*mut c_void, *mut *mut c_void) -> HRESULT;
type MfStartup = unsafe extern "system" fn(u32, u32) -> HRESULT;
type MfShutdown = unsafe extern "system" fn() -> HRESULT;

/// Sistem klasöründeki DLL'in işlevi. DLL bırakılmaz: Media Foundation kendi iş parçacıklarını hemen bitirmeyebilir.
fn system_fn(dll: PCWSTR, name: PCSTR) -> windows::core::Result<unsafe extern "system" fn() -> isize> {
    unsafe {
        let module: HMODULE = LoadLibraryExW(dll, None, LOAD_LIBRARY_SEARCH_SYSTEM32)?;
        GetProcAddress(module, name).ok_or_else(windows::core::Error::from_thread)
    }
}

/// Açılmış Media Foundation; bırakılınca kapanır.
struct Mf(MfShutdown);

impl Mf {
    fn start() -> windows::core::Result<Self> {
        unsafe {
            let startup: MfStartup = std::mem::transmute(system_fn(w!("mfplat.dll"), s!("MFStartup"))?);
            let shutdown: MfShutdown = std::mem::transmute(system_fn(w!("mfplat.dll"), s!("MFShutdown"))?);
            startup(MF_VERSION, MFSTARTUP_NOSOCKET).ok()?;
            Ok(Mf(shutdown))
        }
    }
}

impl Drop for Mf {
    fn drop(&mut self) {
        let _ = unsafe { (self.0)() };
    }
}

struct Camera {
    monitor: IMFSensorActivityMonitor,
    /// `monitor`dan sonra bırakılır (alan sırası).
    _mf: Mf,
}

impl Camera {
    fn start(tx: &Sender<Msg>) -> windows::core::Result<Self> {
        unsafe {
            let create: CreateMonitor = std::mem::transmute(system_fn(w!("mfsensorgroup.dll"), s!("MFCreateSensorActivityMonitor"))?);
            let mf = Mf::start()?;
            let callback: IMFSensorActivitiesReportCallback = CameraWatch { tx: tx.clone() }.into();
            let mut raw = std::ptr::null_mut();
            create(callback.as_raw(), &mut raw).ok()?;
            if raw.is_null() {
                return Err(E_POINTER.into());
            }
            let camera = Camera { monitor: IMFSensorActivityMonitor::from_raw(raw), _mf: mf };
            camera.monitor.Start()?;
            Ok(camera)
        }
    }
}

impl Drop for Camera {
    fn drop(&mut self) {
        unsafe {
            let _ = self.monitor.Stop();
            if let Ok(shutdown) = self.monitor.cast::<IMFShutdown>() {
                let _ = shutdown.Shutdown();
            }
        }
    }
}

#[implement(IMFSensorActivitiesReportCallback)]
struct CameraWatch {
    tx: Sender<Msg>,
}

impl IMFSensorActivitiesReportCallback_Impl for CameraWatch_Impl {
    fn OnActivitiesReport(&self, report: Ref<IMFSensorActivitiesReport>) -> windows::core::Result<()> {
        if let Some(report) = report.as_ref() {
            let _ = self.tx.send(Msg::Camera(unsafe { read_report(report)? }));
        }
        Ok(())
    }
}

unsafe fn read_report(report: &IMFSensorActivitiesReport) -> windows::core::Result<Vec<(String, BTreeSet<u32>)>> {
    let mut out = Vec::new();
    unsafe {
        for i in 0..report.GetCount()? {
            let camera = report.GetActivityReport(i)?;
            let mut pids = BTreeSet::new();
            for p in 0..camera.GetProcessCount()? {
                let process = camera.GetProcessActivity(p)?;
                if process.GetStreamingState()?.as_bool() {
                    pids.insert(process.GetProcessId()?);
                }
            }
            pids.remove(&0);
            out.push((camera_id(&camera), pids));
        }
    }
    Ok(out)
}

/// Kamerayı bildirimler arasında tanımak için; gösterilmez, yazılmaz.
unsafe fn camera_id(camera: &IMFSensorActivityReport) -> String {
    let mut buf = [0u16; 1024];
    let mut len = 0u32;
    let _ = unsafe { camera.GetSymbolicLink(&mut buf, &mut len) };
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..end])
}

// ---------------------------------------------------------------------------------------------
// Süreçler
// ---------------------------------------------------------------------------------------------

/// Süreç kapanınca haber verir (Windows'un bekleme havuzu; yoklama yok).
struct ExitWait {
    wait: HANDLE,
    process: HANDLE,
    context: *mut (u32, Sender<Msg>),
}

impl ExitWait {
    /// `None`: süreç izlenemiyor (korumalı) ya da çoktan kapanmış; kapanmışsa haber hemen gider.
    fn new(pid: u32, tx: &Sender<Msg>) -> Option<Self> {
        unsafe {
            let process = match OpenProcess(PROCESS_SYNCHRONIZE, false, pid) {
                Ok(process) => process,
                Err(e) => {
                    if e.code() == ERROR_INVALID_PARAMETER.to_hresult() {
                        let _ = tx.send(Msg::Exited(pid));
                    }
                    return None;
                }
            };
            let context = Box::into_raw(Box::new((pid, tx.clone())));
            let mut wait = HANDLE::default();
            if RegisterWaitForSingleObject(&mut wait, process, Some(exited), Some(context.cast()), INFINITE, WT_EXECUTEONLYONCE).is_err() {
                drop(Box::from_raw(context));
                let _ = CloseHandle(process);
                return None;
            }
            Some(ExitWait { wait, process, context })
        }
    }
}

unsafe extern "system" fn exited(context: *mut c_void, _timed_out: bool) {
    let (pid, tx) = unsafe { &*context.cast::<(u32, Sender<Msg>)>() };
    let _ = tx.send(Msg::Exited(*pid));
}

impl Drop for ExitWait {
    fn drop(&mut self) {
        unsafe {
            // Süren geri çağrının bitmesi beklenir; sonra bağlam güvenle bırakılır.
            let _ = UnregisterWaitEx(self.wait, Some(INVALID_HANDLE_VALUE));
            let _ = CloseHandle(self.process);
            drop(Box::from_raw(self.context));
        }
    }
}

fn name_of(pid: u32) -> String {
    let mut path = crate::mixer::exe_path(pid).unwrap_or_default();
    if file_name(&path).eq_ignore_ascii_case(WEBVIEW) {
        let host = owner(pid, &processes());
        path = crate::mixer::exe_path(host).unwrap_or(path);
    }
    app_name(description(&path).as_deref(), &path)
}

fn processes() -> HashMap<u32, (u32, String)> {
    let mut out = HashMap::new();
    unsafe {
        let Ok(snapshot) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return out };
        let mut entry = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut more = Process32FirstW(snapshot, &mut entry).is_ok();
        while more {
            let len = entry.szExeFile.iter().position(|&c| c == 0).unwrap_or(entry.szExeFile.len());
            out.insert(entry.th32ProcessID, (entry.th32ParentProcessID, String::from_utf16_lossy(&entry.szExeFile[..len])));
            more = Process32NextW(snapshot, &mut entry).is_ok();
        }
        let _ = CloseHandle(snapshot);
    }
    out
}

/// Exe'nin sürüm bilgisindeki açıklama ("Google Chrome").
fn description(path: &str) -> Option<String> {
    if path.is_empty() {
        return None;
    }
    unsafe {
        let file = HSTRING::from(path);
        let size = GetFileVersionInfoSizeW(&file, None);
        if size == 0 {
            return None;
        }
        let mut block = vec![0u8; size as usize];
        GetFileVersionInfoW(&file, None, size, block.as_mut_ptr().cast()).ok()?;
        let query = |key: &str| -> Option<(*const u16, usize)> {
            let (mut at, mut len) = (std::ptr::null_mut(), 0u32);
            let found = VerQueryValueW(block.as_ptr().cast(), &HSTRING::from(key), &mut at, &mut len).as_bool();
            (found && !at.is_null() && len > 0).then_some((at.cast_const().cast(), len as usize))
        };
        // Dil ve kod sayfası; uzunluk bayt cinsinden.
        let (langs, _) = query("\\VarFileInfo\\Translation").filter(|(_, bytes)| *bytes >= 4)?;
        let (lang, page) = (langs.read_unaligned(), langs.add(1).read_unaligned());
        let (text, len) = query(&format!("\\StringFileInfo\\{lang:04x}{page:04x}\\FileDescription"))?;
        let text = String::from_utf16_lossy(std::slice::from_raw_parts(text, len));
        Some(text.trim_end_matches('\0').to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set(pids: &[u32]) -> BTreeSet<u32> {
        pids.iter().copied().collect()
    }

    fn list(t: &Tracker) -> Vec<(u32, Kind, Option<u64>)> {
        t.uses.iter().map(|u| (u.pid, u.kind, u.since)).collect()
    }

    #[test]
    fn running_use_keeps_its_start() {
        let mut t = Tracker::default();
        let name = |pid: u32| format!("app{pid}");
        t.set(Kind::Mic, &set(&[7]), None, name);
        t.set(Kind::Camera, &set(&[7, 9]), Some(50), name);
        t.set(Kind::Mic, &set(&[7, 8]), Some(90), name);
        assert_eq!(list(&t), [(7, Kind::Mic, None), (7, Kind::Camera, Some(50)), (9, Kind::Camera, Some(50)), (8, Kind::Mic, Some(90))]);
        t.set(Kind::Mic, &set(&[]), Some(99), name);
        assert_eq!(list(&t), [(7, Kind::Camera, Some(50)), (9, Kind::Camera, Some(50))], "kamera kullanımına dokunmaz");
        assert_eq!(t.pids(), set(&[7, 9]));
    }

    #[test]
    fn camera_report_changes_only_its_camera() {
        let mut c = Cameras::default();
        c.report(vec![("a".into(), set(&[1, 2])), ("b".into(), set(&[3]))]);
        c.report(vec![("a".into(), set(&[2]))]);
        assert_eq!(c.pids(), set(&[2, 3]));
        c.report(Vec::new());
        assert_eq!(c.pids(), set(&[2, 3]), "boş bildirim bir şey söylemez");
        c.report(vec![("b".into(), set(&[]))]);
        assert_eq!(c.pids(), set(&[2]));
    }

    #[test]
    fn closed_process_drops_out() {
        let mut c = Cameras::default();
        c.report(vec![("a".into(), set(&[1, 2])), ("b".into(), set(&[1]))]);
        c.exited(1);
        assert_eq!(c.pids(), set(&[2]));
        assert_eq!(c.0.len(), 1);
    }

    #[test]
    fn webview_is_named_after_its_host() {
        let procs: HashMap<u32, (u32, String)> = [
            (1, (0, "explorer.exe".to_string())),
            (10, (1, "Teams.exe".to_string())),
            (11, (10, "msedgewebview2.exe".to_string())),
            (12, (11, "MSEdgeWebView2.exe".to_string())),
            (20, (999, "msedgewebview2.exe".to_string())),
        ]
        .into();
        assert_eq!(owner(12, &procs), 10);
        assert_eq!(owner(10, &procs), 10, "başka uygulamada üst sürece çıkılmaz");
        assert_eq!(owner(20, &procs), 20, "üst süreç kapanmış");
    }

    #[test]
    fn name_falls_back_to_the_exe() {
        assert_eq!(app_name(Some("Google Chrome"), r"C:\x\chrome.exe"), "Google Chrome");
        assert_eq!(app_name(Some(" \u{202e} "), r"C:\x\obs64.exe"), "obs64");
        assert_eq!(app_name(None, r"C:\x\obs64.exe"), "obs64");
        assert_eq!(app_name(Some(&"a".repeat(90)), "x.exe").chars().count(), MAX_NAME);
    }

    #[test]
    fn page_gets_no_process_id() {
        let row = Use { pid: 5, app: "Zoom".into(), kind: Kind::Camera, since: None };
        assert_eq!(serde_json::to_string(&row).unwrap(), r#"{"app":"Zoom","kind":"camera","since":null}"#);
    }
}
