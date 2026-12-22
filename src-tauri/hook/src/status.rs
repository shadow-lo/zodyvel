//! Durum satırı kipi: AI aracı durum satırı girdisindeki plan limitlerini hesap başına `~/.zodyvel/limits/<anahtar>.json`a
//! yazar, sonra kullanıcının önceki durum satırı komutunu aynı girdiyle çalıştırıp çıktısını basar.
//! Önceki komut yoksa kısa bir limit satırı basar. Ne olursa olsun 0 ile çıkar; hata sessizdir.

use std::io::{Read, Write};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use std::{env, fs, thread};

use serde_json::Value;
use zodyvel_hook::limits::{self, CHAIN_FLAG, CHAIN_TIMEOUT_SECS, LIMITS_DIR};

const MAX_INPUT: u64 = 1024 * 1024;
const MAX_OUTPUT: u64 = 64 * 1024;
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub fn run(args: &[String]) -> Option<()> {
    let mut input = Vec::new();
    std::io::stdin().take(MAX_INPUT).read_to_end(&mut input).ok()?;
    let json = input.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&input);
    let windows = serde_json::from_slice::<Value>(json).ok().and_then(|p| limits::windows(&p));
    if let Some(windows) = &windows {
        save(windows);
    }

    let chain = args.iter().position(|a| a == CHAIN_FLAG).and_then(|i| args.get(i + 1)).and_then(|h| limits::hex_decode(h));
    let output = match chain {
        Some(command) => run_chained(&command, &input).unwrap_or_default(),
        None => windows.as_ref().map(limits::line).unwrap_or_default().into_bytes(),
    };
    let mut stdout = std::io::stdout().lock();
    stdout.write_all(&output).ok()?;
    stdout.flush().ok()
}

fn home() -> PathBuf {
    env::var_os("USERPROFILE").map(PathBuf::from).unwrap_or_else(env::temp_dir)
}

/// Bu AI aracının ayar klasörü ve onun hesap dosyası (`~/.zodyvel/limits/<anahtar>.json`).
fn account() -> (String, PathBuf) {
    let home = home();
    let env_dir = env::var("CLAUDE_CONFIG_DIR").ok();
    let dir = limits::config_dir(env_dir.as_deref(), &home.to_string_lossy());
    let path = home.join(".zodyvel").join(LIMITS_DIR).join(format!("{}.json", limits::account_key(&dir)));
    (dir, path)
}

/// Pencereler (ya da giriş noktası) değiştiyse hesap dosyasını yeniden yazar (geçici dosya + ad değiştirme:
/// okuyan yarım dosya görmez). Aynı pencerede yüzde geri gitmez (`limits::merge`).
fn save(windows: &serde_json::Map<String, Value>) {
    let (dir, path) = account();
    // Giriş noktası yalnız bilinen kısa bir ad; uzun ya da garip değer yazılmaz.
    let entry: String = env::var("CLAUDE_CODE_ENTRYPOINT").unwrap_or_default().chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_').take(32).collect();
    let old = fs::read_to_string(&path).unwrap_or_default();
    let windows = limits::merge(&old, windows.clone());
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0);
    // Aynıysa yazılmaz; yalnız "son görülme" 5 dakikadan eskiyse tazelenir (kart "son bilinen · 2 sa önce"yi
    // buradan söyler). Yanıt başına disk yazımı olmaz.
    if limits::same_windows(&old, &windows, &entry) && now.saturating_sub(limits::seen_at(&old)) < limits::SEEN_REFRESH_MS {
        return;
    }
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let tmp = path.with_extension(format!("json.{}.tmp", std::process::id()));
    if fs::write(&tmp, limits::record(&windows, now, &dir, &entry)).is_err() || fs::rename(&tmp, &path).is_err() {
        let _ = fs::remove_file(&tmp);
    }
}

/// AI aracının yaptığı gibi: Git Bash varsa onunla, yoksa PowerShell ile çalıştırır.
fn run_chained(command: &str, input: &[u8]) -> Option<Vec<u8>> {
    let mut process = match git_bash() {
        Some(bash) => {
            let mut c = Command::new(bash);
            c.arg("-c").arg(command);
            c
        }
        None => {
            // Tam yol: köprü kullanıcının yazabildiği klasörde; adla çağrı önce oraya bakardı (W3).
            let root = std::env::var_os("SystemRoot").map(std::path::PathBuf::from).unwrap_or_else(|| r"C:\Windows".into());
            let mut c = Command::new(root.join(r"System32\WindowsPowerShell\v1.0\powershell.exe"));
            c.args(["-NoProfile", "-NonInteractive", "-Command", command]);
            c
        }
    };
    let mut child = process
        .creation_flags(CREATE_NO_WINDOW)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    if let Some(mut stdin) = child.stdin.take() {
        let data = input.to_vec();
        thread::spawn(move || {
            let _ = stdin.write_all(&data);
        });
    }
    let mut stdout = child.stdout.take()?;
    // Yoklama yok (eskiden 15 ms'de bir try_wait, 2-A7): okuyucu çıktı kapanınca kanala yazar, burada süreli beklenir.
    let (done, wait) = std::sync::mpsc::channel();
    thread::spawn(move || {
        let mut out = Vec::new();
        let _ = stdout.by_ref().take(MAX_OUTPUT).read_to_end(&mut out);
        let _ = done.send(out);
    });
    let out = wait.recv_timeout(Duration::from_secs(CHAIN_TIMEOUT_SECS)).ok();
    // Çıktısını kapatıp sürmeye devam eden ya da süresi dolan zincir kapatılır.
    if !matches!(child.try_wait(), Ok(Some(_))) {
        let _ = child.kill();
    }
    let _ = child.wait();
    out
}

fn git_bash() -> Option<PathBuf> {
    let existing = |p: PathBuf| p.is_file().then_some(p);
    if let Some(path) = env::var_os("CLAUDE_CODE_GIT_BASH_PATH").map(PathBuf::from).and_then(existing) {
        return Some(path);
    }
    // PATH'teki git.exe'nin kurulumu: Git\cmd\git.exe → Git\bin\bash.exe.
    for dir in env::split_paths(&env::var_os("PATH").unwrap_or_default()) {
        if !dir.join("git.exe").is_file() {
            continue;
        }
        let root = dir.parent().unwrap_or(Path::new(""));
        for candidate in [root.join("bin").join("bash.exe"), root.join("usr").join("bin").join("bash.exe"), dir.join("bash.exe")] {
            if let Some(path) = existing(candidate) {
                return Some(path);
            }
        }
    }
    ["ProgramFiles", "ProgramW6432", "ProgramFiles(x86)"]
        .iter()
        .filter_map(env::var_os)
        .map(|p| PathBuf::from(p).join("Git").join("bin").join("bash.exe"))
        .chain(env::var_os("LOCALAPPDATA").map(|p| PathBuf::from(p).join("Programs").join("Git").join("bin").join("bash.exe")))
        .find_map(existing)
}
