//! Zody'nin GitHub erişim modeli (W6a, DERIN 6.3; arayüzü J3'te gelir).
//!
//! 1. **`gh` CLI'nin kendi girişi** (önerilen): Zodyvel token görmez. `gh` tam yolla çağrılır (adla değil; PATH'teki
//!    sahte exe çalışmasın), argüman listesiyle (kabuk yok), konsolsuz, süre sınırlı; istem ve güncelleme uyarısı
//!    kapalı. Yalnız okuma: `gh api` yalnız GET ve yalnız göreli API yolu alır.
//! 2. **Yedek: fine-grained, salt okuma token** (Metadata, Contents, Issues, Pull requests: read). Windows Kimlik
//!    Bilgisi Yöneticisi'nde ayrı anahtarda durur; klasik (`ghp_`) ya da uygulama tokenı kabul edilmez. Token
//!    yalnız `http::Client` başlığında kullanılır; ayara, kayda, md'ye gitmez.
//!
//! Eski "GitHub bildirimleri" kaynağının klasik tokenı (`github-token`) yalnız o kaynak açıkken okunur (mod.rs);
//! bu modül onu hiç kullanmaz.
//!
//! Ağ: bu modül kendiliğinden hiçbir istek yapmaz; `gh` yalnız kullanıcının açtığı bir işte çağrılır.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};
use crate::lang::tr;

/// Salt okuma tokenının Kimlik Bilgisi Yöneticisi anahtarı (bildirim kaynağınınkinden ayrı).
pub const READONLY_KEY: &str = "github-readonly";
/// `gh` çağrısının en uzun süresi.
const GH_TIMEOUT: Duration = Duration::from_secs(20);
/// `gh api` yanıtının üst sınırı; fazlası okunup atılır.
const GH_MAX_OUT: u64 = 2 * 1024 * 1024;

/// Kullanılabilir erişim (öncelik sırasıyla).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Access {
    /// `gh` kurulu (giriş durumu ayrıca `gh_login` ile sorulur).
    Gh(PathBuf),
    /// Kimlik Bilgisi Yöneticisi'nde salt okuma token var.
    ReadonlyToken,
    None,
}

/// Ağ kullanmadan şu anki erişim: `gh` bulunursa o, yoksa kayıtlı salt okuma token.
pub fn current() -> Access {
    if let Some(gh) = gh_path() {
        Access::Gh(gh)
    } else if crate::secrets::exists(READONLY_KEY) {
        Access::ReadonlyToken
    } else {
        Access::None
    }
}

/// `gh.exe`'nin bilinen kurulum yerleri, sonra PATH (yalnız mutlak klasörler; çalışma klasörü ve Zodyvel'in
/// kendi klasörü atlanır).
pub fn gh_path() -> Option<PathBuf> {
    let env = |k: &str| std::env::var_os(k).map(PathBuf::from);
    let mut candidates: Vec<PathBuf> = Vec::new();
    for var in ["ProgramFiles", "ProgramW6432"] {
        if let Some(p) = env(var) {
            candidates.push(p.join("GitHub CLI").join("gh.exe"));
        }
    }
    if let Some(p) = env("LOCALAPPDATA") {
        candidates.push(p.join("Programs").join("GitHub CLI").join("gh.exe"));
    }
    if let Some(p) = env("USERPROFILE") {
        candidates.push(p.join("scoop").join("apps").join("gh").join("current").join("bin").join("gh.exe"));
    }
    let own = std::env::current_exe().ok().and_then(|e| e.parent().map(Path::to_path_buf));
    if let Some(path) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&path) {
            if dir.is_absolute() && own.as_deref() != Some(dir.as_path()) {
                candidates.push(dir.join("gh.exe"));
            }
        }
    }
    candidates.into_iter().find(|p| p.is_file())
}

/// `gh api` için yol denetimi: göreli API yolu, yalnız güvenli karakterler (sorgu dizgisi serbest ama boşluk,
/// `..`, şema ve `-` ile başlayan argüman yok: `gh`'a bayrak sokulamasın).
pub fn valid_api_path(path: &str) -> bool {
    path.starts_with('/')
        && path.len() <= 512
        // `..` bölüm olarak yok (karşılaştırmadaki `ana...dal` serbest), kodlanmış nokta da yok.
        && !path.split(['/', '?', '&']).any(|seg| seg == ".." || seg == ".")
        && !path.to_ascii_lowercase().contains("%2e")
        && !path.contains("://")
        && path.chars().all(|c| c.is_ascii_alphanumeric() || "/-_.?=&%,+:".contains(c))
}

/// `gh auth status` çıktısından hesap adı (token maskeli olsa da satırlar tutulmaz, yalnız ad).
pub fn parse_login(status_output: &str) -> Option<String> {
    for line in status_output.lines() {
        let line = line.trim();
        let rest = line.split_once("Logged in to github.com account ").map(|(_, r)| r).or_else(|| line.split_once("Logged in to github.com as ").map(|(_, r)| r));
        if let Some(rest) = rest {
            let login: String = rest.chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '-').collect();
            if !login.is_empty() {
                return Some(login);
            }
        }
    }
    None
}

/// Fine-grained token biçimi (salt okuma yedeği yalnız bunu kabul eder).
pub fn readonly_token_problem(token: &str) -> Option<&'static str> {
    let t = token.trim();
    if t.is_empty() || t.chars().any(|c| c.is_whitespace() || c.is_control()) || t.len() > 255 {
        Some(tr("Token geçersiz görünüyor."))
    } else if t.starts_with("ghp_") {
        Some(tr("Bu klasik token; Zody için fine-grained (github_pat_ ile başlayan), salt okuma token gerekli."))
    } else if !t.starts_with("github_pat_") {
        Some(tr("Fine-grained token github_pat_ ile başlar."))
    } else {
        None
    }
}

pub fn readonly_token_save(token: &str) -> Result<(), String> {
    if let Some(problem) = readonly_token_problem(token) {
        return Err(problem.into());
    }
    crate::secrets::write(READONLY_KEY, token.trim())
}

pub fn readonly_token_forget() -> Result<(), String> {
    crate::secrets::delete(READONLY_KEY)
}

/// `gh`'ı güvenli biçimde çalıştırır: konsolsuz, istemsiz, süre sınırlı; stdout sınırlı, stderr boşaltılıp atılır.
fn run_gh(gh: &Path, args: &[&str]) -> Result<(bool, Vec<u8>), String> {
    let mut c = Command::new(gh);
    c.args(args)
        .env("GH_PROMPT_DISABLED", "1")
        .env("GH_NO_UPDATE_NOTIFIER", "1")
        .env("GH_SPINNER_DISABLED", "1")
        .env("NO_COLOR", "1")
        .env("GH_PAGER", "")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000);
    }
    let mut child = c.spawn().map_err(|_| tr("GitHub CLI başlatılamadı.").to_string())?;
    let (mut out, mut err) = (child.stdout.take(), child.stderr.take());
    let reader = std::thread::spawn(move || {
        let mut bytes = Vec::new();
        if let Some(o) = out.as_mut() {
            let _ = o.by_ref().take(GH_MAX_OUT).read_to_end(&mut bytes);
            let _ = std::io::copy(o, &mut std::io::sink());
        }
        bytes
    });
    // stderr içeriği kullanılmaz (giriş bilgisi içerebilir); yalnız boru tıkanmasın diye boşaltılır. `gh auth
    // status` çıktısını stderr'e yazar: o çağrıda ayrıca okunur.
    let err_reader = std::thread::spawn(move || {
        let mut bytes = Vec::new();
        if let Some(e) = err.as_mut() {
            let _ = e.by_ref().take(64 * 1024).read_to_end(&mut bytes);
            let _ = std::io::copy(e, &mut std::io::sink());
        }
        bytes
    });
    let deadline = Instant::now() + GH_TIMEOUT;
    let status = loop {
        match child.try_wait() {
            Ok(Some(s)) => break s,
            Ok(None) if Instant::now() >= deadline => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(tr("GitHub CLI zamanında bitmedi.").into());
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(25)),
            Err(_) => return Err(tr("GitHub CLI beklenirken hata oldu.").into()),
        }
    };
    let mut stdout = reader.join().unwrap_or_default();
    let stderr = err_reader.join().unwrap_or_default();
    if args.first() == Some(&"auth") {
        stdout.extend(stderr);
    }
    Ok((status.success(), stdout))
}

/// `gh`'da github.com girişi var mı; varsa hesap adı. Ağ kullanır (gh tokenı doğrular): yalnız kullanıcı
/// istediğinde çağrılır.
pub fn gh_login(gh: &Path) -> Result<Option<String>, String> {
    let (ok, out) = run_gh(gh, &["auth", "status", "--hostname", "github.com"])?;
    let login = parse_login(&String::from_utf8_lossy(&out));
    Ok(if ok { login.or_else(|| Some(String::new())) } else { None })
}

/// Bir GET yanıtı: durum, koşullu istek için `ETag`, kalan istek hakkı ve gövde (güvenilmeyen veri).
#[derive(Debug, Default, PartialEq)]
pub struct Resp {
    pub status: u16,
    pub etag: Option<String>,
    pub rate_remaining: Option<u64>,
    pub body: Vec<u8>,
}

/// `gh api -i` çıktısı: durum satırı, başlıklar, boş satır, gövde. 304 gibi durumlarda `gh` hata koduyla
/// çıksa da çıktı aynı biçimdedir. Yalnız ETag ve kalan hak okunur; diğer başlıklar atılır.
pub fn parse_include(out: &[u8]) -> Option<Resp> {
    let split = out.windows(4).position(|w| w == b"\r\n\r\n").map(|i| (i, 4)).or_else(|| out.windows(2).position(|w| w == b"\n\n").map(|i| (i, 2)));
    let (head, body) = match split {
        Some((i, n)) => (&out[..i], out[i + n..].to_vec()),
        None => (out, Vec::new()),
    };
    let head = std::str::from_utf8(head).ok()?;
    let mut lines = head.lines();
    let status: u16 = lines.next()?.strip_prefix("HTTP/")?.split_whitespace().nth(1)?.parse().ok()?;
    let mut r = Resp { status, body, ..Resp::default() };
    for line in lines {
        let Some((name, value)) = line.split_once(':') else { continue };
        let value = value.trim();
        if name.eq_ignore_ascii_case("etag") && valid_etag(value) {
            r.etag = Some(value.to_owned());
        } else if name.eq_ignore_ascii_case("x-ratelimit-remaining") {
            r.rate_remaining = value.parse().ok();
        }
    }
    Some(r)
}

/// ETag yalnız görünür ASCII (başlığa ya da `gh` argümanına bir şey sızmasın).
pub fn valid_etag(e: &str) -> bool {
    !e.is_empty() && e.len() <= 200 && e.chars().all(|c| c.is_ascii_graphic() || c == ' ')
}

fn via_gh(gh: &Path, path: &str, etag: Option<&str>) -> Result<Resp, String> {
    let header = etag.filter(|e| valid_etag(e)).map(|e| format!("If-None-Match: {e}"));
    let mut args = vec!["api", "-i", "--method", "GET", path];
    if let Some(h) = header.as_deref() {
        args.extend(["-H", h]);
    }
    let (_, out) = run_gh(gh, &args)?;
    parse_include(&out).ok_or_else(|| tr("GitHub CLI isteği başarısız (giriş yapılmamış olabilir: gh auth login).").into())
}

fn via_token(path: &str, etag: Option<&str>) -> Result<Resp, String> {
    let token = crate::secrets::read(READONLY_KEY).ok_or(tr("Salt okuma token okunamadı."))?;
    let r = super::http::Client::new()?.get_if_none_match(path, &token, etag.filter(|e| valid_etag(e)));
    drop(token);
    let r = r?;
    Ok(Resp { status: r.status, etag: r.etag.filter(|e| valid_etag(e)), rate_remaining: r.rate_remaining, body: r.body.into_bytes() })
}

/// Salt okuma koşullu GET: önce `gh`; `gh` yanıt veremezse (giriş yok) ve token kayıtlıysa token. 200 ve 304
/// dışındaki durumlar da döner (çağıran karar verir).
pub fn get_cached(path: &str, etag: Option<&str>) -> Result<Resp, String> {
    if !valid_api_path(path) {
        return Err(tr("Geçersiz GitHub yolu.").into());
    }
    match current() {
        Access::Gh(gh) => match via_gh(&gh, path, etag) {
            Ok(r) if r.status != 401 => Ok(r),
            other if crate::secrets::exists(READONLY_KEY) => via_token(path, etag).or(other),
            other => other,
        },
        Access::ReadonlyToken => via_token(path, etag),
        Access::None => Err(tr("GitHub erişimi yok: gh auth login ya da salt okuma token gerekli.").into()),
    }
}

/// Salt okuma tokenını doğrular: hesap adı (ağ kullanır; yalnız kullanıcı isteyince).
pub fn readonly_token_login() -> Result<String, String> {
    let r = via_token("/user", None)?;
    if r.status != 200 {
        return Err(super::api::status_error(r.status));
    }
    let v: serde_json::Value = serde_json::from_slice(&r.body).map_err(|_| tr("GitHub yanıtı okunamadı.").to_owned())?;
    let login: String = v["login"].as_str().unwrap_or_default().chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-').take(39).collect();
    Ok(login)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn api_path_is_relative_and_flag_free() {
        assert!(valid_api_path("/repos/shadow/zodyvel/forks?per_page=100&sort=newest"));
        assert!(valid_api_path("/repos/a/b/compare/main...veli:b:main"));
        for bad in ["repos/x", "/a b", "/../x", "/a/..", "/a/%2E%2e/x", "https://evil", "/x\n", "/x;calc", "/x`y`", "/x'"] {
            assert!(!valid_api_path(bad), "{bad}");
        }
        assert!(!valid_api_path(&format!("/{}", "a".repeat(600))));
    }

    #[test]
    fn login_parsed_from_status() {
        let new = "github.com\n  ✓ Logged in to github.com account shadow-lo (keyring)\n  - Token: gho_************************************\n";
        assert_eq!(parse_login(new).as_deref(), Some("shadow-lo"));
        assert_eq!(parse_login("✓ Logged in to github.com as ali (oauth_token)").as_deref(), Some("ali"));
        assert_eq!(parse_login("You are not logged into any GitHub hosts."), None);
    }

    #[test]
    fn include_output_parsed() {
        let out = b"HTTP/2.0 304 Not Modified\r\nEtag: W/\"abc\"\r\nX-Ratelimit-Remaining: 4990\r\nAuthorization: x\r\n\r\n";
        let r = parse_include(out).unwrap();
        assert_eq!((r.status, r.etag.as_deref(), r.rate_remaining, r.body.len()), (304, Some("W/\"abc\""), Some(4990), 0));
        let r = parse_include(b"HTTP/2.0 200 OK\nETag: \"x\ny\"\n\n[1]").unwrap();
        assert_eq!((r.status, r.body.as_slice()), (200, b"[1]".as_slice()));
        assert!(parse_include(b"bozuk").is_none());
        assert!(!valid_etag("a\r\nX: y") && !valid_etag("") && valid_etag("W/\"9f\""));
    }

    #[test]
    fn only_fine_grained_tokens_for_readonly() {
        assert!(readonly_token_problem("github_pat_11ABCDEF_x").is_none());
        assert!(readonly_token_problem("ghp_abc").unwrap().contains("klasik"));
        assert!(readonly_token_problem("gho_abc").is_some());
        assert!(readonly_token_problem("github_pat_ a").is_some());
        assert!(readonly_token_problem("").is_some());
    }
}
