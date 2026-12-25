//! Onay isteğindeki riski tanır: toplu silme, proje dışına yazma, zorla push ve bağlantı (symlink/junction) olan hedef.
//!
//! Köprüde, kırpılmamış olayın üstünde çalışır (adaya giden metin 1200 karakterde kesilir). Hiçbir komutu çalıştırmaz,
//! ağa çıkmaz: ağ yolları ve ağ sürücüleri diske sorulmadan "proje dışı" sayılır (yoksa `\\sunucu\…` bağlantısı
//! kimlik bilgisi sızdırabilirdi). Uyarı yardımcıdır, güvenlik sınırı değil: betik dosyasının içi, `python -c` ve
//! şifrelenmiş komutlar okunmaz. Tanınmayan bir şey "güvenli" demek değildir.

use std::collections::HashMap;
use std::path::PathBuf;

use serde_json::{Value, json};

/// Karta en çok bu kadar satır gider.
const MAX_RISKS: usize = 6;
/// Bir hedefin ve komut parçasının en çok uzunluğu (karakter).
const MAX_FIELD: usize = 400;
/// Taranan komutun üst sınırı (karakter).
const MAX_SCAN: usize = 200_000;
/// İç içe komutlar (`bash -c "…"`, `$(…)`).
const MAX_DEPTH: u8 = 4;
/// Bir yoldaki en çok bağlantı adımı (döngüye karşı).
const MAX_HOPS: usize = 32;
/// Bundan çok dosya adı verilen silme toplu sayılır.
const MANY: usize = 5;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Delete,
    Write,
    Push,
}

impl Kind {
    pub fn as_str(self) -> &'static str {
        match self {
            Kind::Delete => "delete",
            Kind::Write => "write",
            Kind::Push => "push",
        }
    }
    fn parse(s: &str) -> Option<Self> {
        [Kind::Delete, Kind::Write, Kind::Push].into_iter().find(|k| k.as_str() == s)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Risk {
    pub kind: Kind,
    /// Klasör, joker ya da çok sayıda dosya siliyor.
    pub bulk: bool,
    /// Gerçek hedef: bağlantılar çözülmüş tam yol, push'ta "origin/main". Komuttan anlaşılmıyorsa boş ya da ham metin.
    pub target: String,
    /// Hedef proje klasörünün dışında; `None`: komuttan anlaşılmıyor.
    pub outside: Option<bool>,
    /// Yazan yol bir bağlantı; `target` onun gerçek hedefidir.
    pub link: bool,
    /// Komutun bu riski taşıyan parçası (kartta boyanır).
    pub part: String,
}

impl Risk {
    fn to_json(&self) -> Value {
        json!({ "kind": self.kind.as_str(), "bulk": self.bulk, "target": self.target, "outside": self.outside, "link": self.link, "part": self.part })
    }

    fn from_json(v: &Value) -> Option<Risk> {
        let text = |k: &str| clip(v.get(k).and_then(Value::as_str).unwrap_or(""));
        let flag = |k: &str| v.get(k).and_then(Value::as_bool);
        Some(Risk {
            kind: Kind::parse(v.get("kind")?.as_str()?)?,
            bulk: flag("bulk").unwrap_or(false),
            target: text("target"),
            outside: flag("outside"),
            link: flag("link").unwrap_or(false),
            part: text("part"),
        })
    }
}

fn clip(s: &str) -> String {
    let s = s.trim();
    if s.chars().count() > MAX_FIELD { s.chars().take(MAX_FIELD).collect::<String>() + "…" } else { s.to_owned() }
}

/// Köprünün olaya eklediği `risk` alanı. Risk yoksa boş dizi (alanın hiç olmaması eski köprü demektir).
pub fn to_value(risks: &[Risk]) -> Value {
    Value::Array(risks.iter().map(Risk::to_json).collect())
}

/// `risk` alanını okur; alan yoksa (eski köprü) `None`.
pub fn from_value(value: Option<&Value>) -> Option<Vec<Risk>> {
    Some(value?.as_array()?.iter().take(MAX_RISKS).filter_map(Risk::from_json).collect())
}

/// Bir yol bağlantıysa gösterdiği yeri verir (yalnız o parça; zinciri `real_path` izler).
type ReadLink<'a> = &'a dyn Fn(&str) -> Option<String>;

/// Onay isteğindeki riskler. `project`: aracın bildirdiği proje klasörü (yoksa çalışma klasörünün git kökü).
pub fn find(tool: &str, input: &Value, cwd: &str, project: Option<&str>) -> Vec<Risk> {
    scan(tool, input, cwd, project, &disk_link, &git_root)
}

/// Diske hiç bakmadan (eski köprü): bağlantılar çözülmez.
pub fn find_lexical(tool: &str, input: &Value, cwd: &str) -> Vec<Risk> {
    scan(tool, input, cwd, None, &|_| None, &|_| None)
}

fn scan(tool: &str, input: &Value, cwd: &str, project: Option<&str>, link: ReadLink, git: &dyn Fn(&str) -> Option<String>) -> Vec<Risk> {
    let env = Env::current();
    let start = absolute(cwd, None, &env);
    let mut roots: Vec<Root> = Vec::new();
    for dir in [project.and_then(|p| absolute(p, None, &env)), start.as_deref().map(|c| git(c).unwrap_or_else(|| c.to_owned()))].into_iter().flatten() {
        let real = real_path(&dir, link);
        roots.push(Root { path: dir, real });
    }
    let mut s = Scan { env, roots, cwd: start, vars: HashMap::new(), stack: Vec::new(), link, out: Vec::new() };
    let text = |keys: &[&str]| keys.iter().find_map(|k| input.get(*k).and_then(Value::as_str));
    match tool {
        "Bash" | "PowerShell" | "shell" | "exec_command" => {
            let ps = tool == "PowerShell";
            match ["command", "cmd"].iter().find_map(|k| input.get(*k)) {
                Some(Value::String(command)) => s.run(command, ps, 0),
                // Codex komutu dizi olarak da verebilir: ["bash", "-lc", "…"].
                Some(Value::Array(items)) => {
                    let words: Vec<String> = items.iter().filter_map(Value::as_str).map(str::to_owned).collect();
                    let part = words.join(" ");
                    s.command(&words, ps, false, &part, 0);
                }
                _ => {}
            }
        }
        "Edit" | "MultiEdit" | "Write" | "NotebookEdit" => {
            if let Some(path) = text(&["file_path", "notebook_path"]) {
                s.write(path, path);
            }
        }
        "apply_patch" => {
            const HEADS: [&str; 4] = ["*** Update File: ", "*** Add File: ", "*** Delete File: ", "*** Move to: "];
            for line in text(&["command", "input", "patch"]).unwrap_or("").lines() {
                if let Some(path) = HEADS.iter().find_map(|h| line.strip_prefix(h)) {
                    s.write(path.trim(), path.trim());
                }
            }
        }
        _ => {}
    }
    s.out
}

// ---------------------------------------------------------------- yollar

struct Env {
    home: Option<String>,
    temps: Vec<String>,
    vars: HashMap<String, String>,
}

impl Env {
    /// Yalnız klasör gösteren bilinen değişkenler: diğerlerinin değeri (anahtar, parola) karta yazılmaz.
    fn current() -> Env {
        let get = |k: &str| std::env::var(k).ok().filter(|v| !v.is_empty());
        let mut vars = HashMap::new();
        for key in ["USERPROFILE", "APPDATA", "LOCALAPPDATA", "TEMP", "TMP", "PROGRAMFILES", "PROGRAMDATA", "SYSTEMROOT", "PUBLIC"] {
            if let Some(value) = get(key) {
                vars.insert(key.to_lowercase(), value);
            }
        }
        let home = get("USERPROFILE");
        if let Some(home) = &home {
            vars.insert("home".into(), home.clone());
        }
        let mut temps: Vec<String> = ["temp", "tmp"].iter().filter_map(|k| vars.get(*k).cloned()).collect();
        temps.extend(vars.get("localappdata").map(|l| format!("{l}\\Temp")));
        Env { home, temps, vars }
    }
}

struct Root {
    path: String,
    real: String,
}

/// `base` ya da onun altı ise alt yol ("" = kendisi); Windows gibi harf büyüklüğüne bakmaz.
fn under(base: &str, path: &str) -> Option<String> {
    let (b, p) = (base.trim_end_matches('\\').to_lowercase(), path.trim_end_matches('\\').to_lowercase());
    let rest = p.strip_prefix(&b)?;
    if rest.is_empty() { Some(String::new()) } else { rest.strip_prefix('\\').map(str::to_owned) }
}

fn is_drive(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() >= 2 && b[0].is_ascii_alphabetic() && b[1] == b':'
}

fn is_network(path: &str) -> bool {
    path.starts_with(r"\\")
}

/// Metni tam Windows yoluna çevirir (`.` ve `..` çözülür, diske bakılmaz). Git Bash yolları (`/c/…`, `/tmp`) tanınır.
/// Göreli yol `cwd` bilinmiyorsa `None`.
fn absolute(text: &str, cwd: Option<&str>, env: &Env) -> Option<String> {
    let mut path = text.trim().replace('/', "\\");
    for prefix in [r"\\?\UNC\", r"\??\UNC\"] {
        if let Some(rest) = path.strip_prefix(prefix) {
            path = format!(r"\\{rest}");
        }
    }
    for prefix in [r"\\?\", r"\??\", r"\\.\"] {
        if let Some(rest) = path.strip_prefix(prefix) {
            path = rest.to_owned();
        }
    }
    if path.is_empty() {
        return None;
    }
    if path == "~" || path.starts_with("~\\") {
        path = format!("{}{}", env.home.as_deref()?, &path[1..]);
    }
    if is_network(&path) {
        return Some(normalize(r"\\", &path[2..]));
    }
    if is_drive(&path) {
        let (drive, rest) = path.split_at(2);
        if rest.is_empty() || rest.starts_with('\\') {
            return Some(normalize(&format!("{}\\", drive.to_uppercase()), rest));
        }
        // "C:dosya": o sürücünün çalışma klasörüne göre; bilinmez.
        return None;
    }
    if let Some(rest) = path.strip_prefix('\\') {
        let unix = rest.strip_prefix("cygdrive\\").or_else(|| rest.strip_prefix("mnt\\")).unwrap_or(rest);
        let (first, tail) = unix.split_once('\\').unwrap_or((unix, ""));
        if first.len() == 1 && first.as_bytes()[0].is_ascii_alphabetic() {
            return Some(normalize(&format!("{}:\\", first.to_uppercase()), tail));
        }
        if first == "tmp"
            && let Some(temp) = env.temps.first()
        {
            return Some(normalize(&format!("{}\\", temp.trim_end_matches('\\')), tail));
        }
        // Git Bash'in kendi kökü ("/etc", "/usr"): diskteki yeri bilinmez, uydurma yol gösterilmez.
        if text.trim().starts_with('/') {
            return None;
        }
        // "\klasör": bulunulan sürücünün kökü.
        let drive = cwd.filter(|c| is_drive(c)).map_or("C:", |c| &c[..2]);
        return Some(normalize(&format!("{drive}\\"), rest));
    }
    let base = cwd?;
    let head = if is_network(base) { r"\\" } else { &base[..3.min(base.len())] };
    Some(normalize(head, &format!("{}\\{path}", base.strip_prefix(head).unwrap_or(""))))
}

/// `head` ("C:\" ya da "\\") altında `rest`i `.`/`..` çözülmüş olarak birleştirir; kökün üstüne çıkılmaz.
fn normalize(head: &str, rest: &str) -> String {
    // "C:\Temp\" gibi klasörle başlayan baş da parçalara ayrılır.
    let (root, joined) = if is_drive(head) { (&head[..3], format!("{}\\{rest}", &head[3..])) } else { (head, rest.to_owned()) };
    let mut parts: Vec<&str> = Vec::new();
    for part in joined.split('\\') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            other => parts.push(other),
        }
    }
    format!("{root}{}", parts.join("\\"))
}

/// Yoldaki bağlantıları sırayla çözer. Ağ yoluna çıkan bağlantı izlenmez, hedefi yazılır.
fn real_path(path: &str, link: ReadLink) -> String {
    if is_network(path) || !is_drive(path) || path.len() < 3 {
        return path.to_owned();
    }
    let env = Env { home: None, temps: Vec::new(), vars: HashMap::new() };
    let mut todo: Vec<String> = path[3..].split('\\').rev().filter(|p| !p.is_empty()).map(str::to_owned).collect();
    let mut done = path[..3].to_owned();
    let mut hops = 0;
    while let Some(part) = todo.pop() {
        let next = format!("{}\\{part}", done.trim_end_matches('\\'));
        // Joker içeren parça bir dosya adı değildir.
        let target = if hops < MAX_HOPS && !part.contains(['*', '?']) { link(&next) } else { None };
        let Some(target) = target.and_then(|t| absolute(&t, Some(&done), &env)) else {
            done = next;
            continue;
        };
        hops += 1;
        if is_network(&target) || target.len() < 3 {
            todo.reverse();
            return [vec![target], todo].concat().join("\\");
        }
        todo.extend(target[3..].split('\\').rev().filter(|p| !p.is_empty()).map(str::to_owned));
        done = target[..3].to_owned();
    }
    done
}

/// Diskteki bağlantı (symlink ya da junction). OneDrive yer tutucuları bağlantı sayılmaz.
fn disk_link(path: &str) -> Option<String> {
    if !local_drive(path) {
        return None;
    }
    let meta = std::fs::symlink_metadata(path).ok()?;
    if !meta.file_type().is_symlink() {
        return None;
    }
    let target = std::fs::read_link(path).ok()?.to_str()?.to_owned();
    // Sürücü harfi olmayan birim bağlama noktası: çevrilemez, yol olduğu gibi kalır.
    (!target.to_lowercase().contains("volume{")).then_some(target)
}

/// Ağ sürücüsüne (Z: gibi) sorulmaz: kopuksa araç saniyelerce beklerdi.
fn local_drive(path: &str) -> bool {
    use windows::Win32::Storage::FileSystem::GetDriveTypeW;
    use windows::core::HSTRING;
    const DRIVE_REMOVABLE: u32 = 2;
    const DRIVE_FIXED: u32 = 3;
    const DRIVE_RAMDISK: u32 = 6;
    is_drive(path) && matches!(unsafe { GetDriveTypeW(&HSTRING::from(format!("{}\\", &path[..2]))) }, DRIVE_REMOVABLE | DRIVE_FIXED | DRIVE_RAMDISK)
}

/// Çalışma klasörünün git kökü. Kullanıcı klasörünün kendisi (ya da üstü) proje sayılmaz.
fn git_root(cwd: &str) -> Option<String> {
    if !local_drive(cwd) {
        return None;
    }
    let home = std::env::var("USERPROFILE").unwrap_or_default();
    let mut dir = PathBuf::from(cwd);
    for _ in 0..40 {
        let text = dir.to_str()?.to_owned();
        if !home.is_empty() && under(&text, &home).is_some() {
            return None;
        }
        if dir.join(".git").symlink_metadata().is_ok() {
            return Some(text);
        }
        if !dir.pop() {
            return None;
        }
    }
    None
}

// ---------------------------------------------------------------- komut metnini parçalama

/// Değişken adı metinde bu iki işaretin arasında durur; değeri komut sırası gelince konur.
const VAR: char = '\u{1}';
const END: char = '\u{2}';

#[derive(Debug, Default)]
struct Cmd {
    words: Vec<String>,
    /// `>` ile yazılan dosyalar.
    out: Vec<String>,
    /// `<<EOF` metinleri.
    heredoc: Vec<String>,
    /// Önceki komutun çıktısını alıyor.
    piped: bool,
    part: String,
    /// `(` / `)`: alt kabuk başı ve sonu.
    paren: Option<bool>,
}

#[derive(Clone, Copy, PartialEq)]
enum Next {
    Word,
    Out,
    Skip,
    Heredoc,
}

struct Lexer<'a> {
    src: &'a [char],
    ps: bool,
    i: usize,
    start: usize,
    word: String,
    has: bool,
    next: Next,
    cmd: Cmd,
    cmds: Vec<Cmd>,
    /// `$(…)` ve `` `…` `` içindeki komutlar.
    subs: Vec<String>,
    waiting: Vec<String>,
}

impl Lexer<'_> {
    fn at(&self, n: usize) -> char {
        self.src.get(self.i + n).copied().unwrap_or('\0')
    }

    fn push(&mut self, c: char) {
        self.word.push(c);
        self.has = true;
    }

    fn end_word(&mut self) {
        if !self.has {
            return;
        }
        let word = std::mem::take(&mut self.word);
        self.has = false;
        match std::mem::replace(&mut self.next, Next::Word) {
            Next::Word => self.cmd.words.push(word),
            Next::Out => self.cmd.out.push(word),
            Next::Heredoc => self.waiting.push(word),
            Next::Skip => {}
        }
    }

    fn end_cmd(&mut self, pipe: bool) {
        self.end_word();
        self.next = Next::Word;
        let mut cmd = std::mem::take(&mut self.cmd);
        if !cmd.words.is_empty() || !cmd.out.is_empty() {
            cmd.part = self.src[self.start..self.i].iter().collect::<String>().trim().to_owned();
            self.cmds.push(cmd);
        }
        self.cmd.piped = pipe;
    }

    /// `open` konumundaki parantezin içi; `i` kapanışın üstüne gelir.
    fn inside_parens(&mut self) -> String {
        let from = self.i + 1;
        let (mut depth, mut quote) = (0usize, '\0');
        while self.i < self.src.len() {
            let c = self.src[self.i];
            match c {
                _ if quote != '\0' => {
                    if c == quote {
                        quote = '\0';
                    }
                }
                '\'' | '"' => quote = c,
                '(' => depth += 1,
                ')' => {
                    depth -= 1;
                    if depth == 0 {
                        break;
                    }
                }
                _ => {}
            }
            self.i += 1;
        }
        self.src[from.min(self.i)..self.i].iter().collect()
    }

    /// `$…`: değişken ya da alt komut. `i` son karakterin üstünde kalır.
    fn dollar(&mut self) {
        let name_char = |c: char| c.is_alphanumeric() || c == '_';
        if self.at(1) == '(' {
            self.i += 1;
            let inner = self.inside_parens();
            self.subs.push(inner);
            "$(…)".chars().for_each(|c| self.push(c));
            return;
        }
        let brace = self.at(1) == '{';
        let mut j = self.i + 1 + usize::from(brace);
        let from = j;
        while j < self.src.len() && (name_char(self.src[j]) || (self.src[j] == ':' && self.src.get(j + 1).is_some_and(|c| name_char(*c)))) {
            j += 1;
        }
        let name: String = self.src[from..j].iter().collect();
        if name.is_empty() || (brace && self.src.get(j) != Some(&'}')) {
            return self.push('$');
        }
        self.i = if brace { j } else { j - 1 };
        self.push(VAR);
        name.chars().for_each(|c| self.word.push(c));
        self.push(END);
    }

    fn escape(&mut self) {
        let next = self.at(1);
        self.i += 1;
        if next == '\r' && self.at(1) == '\n' {
            self.i += 1;
        } else if next != '\n' && next != '\0' {
            self.push(next);
        }
    }

    fn double_quoted(&mut self) {
        self.has = true;
        self.i += 1;
        while self.i < self.src.len() {
            match self.src[self.i] {
                '"' => return,
                '$' => self.dollar(),
                '`' if self.ps => self.escape(),
                '`' => self.backtick(),
                '\\' if !self.ps && matches!(self.at(1), '"' | '\\' | '$' | '`' | '\n') => self.escape(),
                c => self.push(c),
            }
            self.i += 1;
        }
    }

    fn backtick(&mut self) {
        let from = self.i + 1;
        self.i = from;
        while self.i < self.src.len() && self.src[self.i] != '`' {
            self.i += 1;
        }
        self.subs.push(self.src[from..self.i].iter().collect());
        "$(…)".chars().for_each(|c| self.push(c));
    }

    /// PowerShell çok satırlı metni: `@'` … satır başında `'@`.
    fn here_string(&mut self) {
        let close = [self.at(1), '@'];
        self.i += 2;
        self.has = true;
        while self.i < self.src.len() {
            if self.src[self.i] == '\n' && self.src.get(self.i + 1..self.i + 3) == Some(&close[..]) {
                self.i += 2;
                return;
            }
            let c = self.src[self.i];
            self.word.push(c);
            self.i += 1;
        }
    }

    /// Satır bitti: bekleyen `<<EOF` metinleri okunur, komut sayılmaz.
    fn heredocs(&mut self) {
        for end in std::mem::take(&mut self.waiting) {
            let mut body = String::new();
            while self.i + 1 < self.src.len() {
                let from = self.i + 1;
                let to = self.src[from..].iter().position(|c| *c == '\n').map_or(self.src.len(), |n| from + n);
                let line: String = self.src[from..to].iter().collect();
                self.i = to;
                if line.trim() == end.trim_start_matches('-') {
                    break;
                }
                body.push_str(&line);
                body.push('\n');
            }
            if let Some(last) = self.cmds.last_mut() {
                last.heredoc.push(body);
            }
        }
    }

    fn redirect(&mut self) {
        // "2>": sayı dosya tanıtıcısıdır, komutun parçası değil.
        if self.has && (self.word.chars().all(|c| c.is_ascii_digit()) || self.word == "*") {
            self.word.clear();
            self.has = false;
        }
        self.end_word();
        if matches!(self.at(1), '>' | '|') {
            self.i += 1;
        }
        if self.at(1) == '&' && (self.at(2).is_ascii_digit() || self.at(2) == '-') {
            self.i += 2;
            return;
        }
        if self.at(1) == '&' {
            self.i += 1;
        }
        self.next = Next::Out;
    }

    fn run(mut self) -> (Vec<Cmd>, Vec<String>) {
        while self.i < self.src.len() {
            let c = self.src[self.i];
            if self.cmd.words.is_empty() && self.cmd.out.is_empty() && !self.has {
                self.start = self.i;
            }
            match c {
                '\n' => {
                    // Satır sonu `|` komutu kesmez.
                    let piped = self.cmd.piped && self.cmd.words.is_empty() && !self.has;
                    self.end_cmd(piped);
                    self.heredocs();
                }
                _ if c.is_whitespace() => self.end_word(),
                ';' => self.end_cmd(false),
                '&' if self.at(1) == '>' => {
                    self.end_word();
                    self.i += 1;
                    self.redirect();
                }
                '&' => {
                    self.end_cmd(false);
                    self.i += usize::from(self.at(1) == '&');
                }
                '|' => {
                    let or = self.at(1) == '|';
                    self.end_cmd(!or);
                    self.i += usize::from(or || self.at(1) == '&');
                }
                '(' | ')' => {
                    self.end_cmd(false);
                    self.cmds.push(Cmd { paren: Some(c == '('), ..Cmd::default() });
                }
                '{' if !self.has && self.at(1).is_whitespace() => self.end_cmd(false),
                '}' if !self.has => self.end_cmd(false),
                '#' if !self.has => {
                    while self.i + 1 < self.src.len() && self.at(1) != '\n' {
                        self.i += 1;
                    }
                }
                '@' if self.ps && !self.has && matches!(self.at(1), '\'' | '"') => self.here_string(),
                '\'' => {
                    self.has = true;
                    self.i += 1;
                    while self.i < self.src.len() && self.src[self.i] != '\'' {
                        let c = self.src[self.i];
                        self.word.push(c);
                        self.i += 1;
                    }
                }
                '"' => self.double_quoted(),
                '$' => self.dollar(),
                '`' if self.ps => self.escape(),
                '`' => self.backtick(),
                // Bash'te `\` kaçıştır, ama tırnaksız yazılmış Windows yolu da okunabilsin (Codex komutu PowerShell olabilir).
                '\\' if !self.ps && !(self.at(1).is_alphanumeric() || matches!(self.at(1), '.' | '_')) => self.escape(),
                '%' if self.percent() => {}
                '>' => self.redirect(),
                '<' => {
                    self.end_word();
                    if self.at(1) == '<' && self.at(2) != '<' {
                        self.i += 1;
                        self.next = Next::Heredoc;
                    } else {
                        self.i += if self.at(1) == '<' { 2 } else { 0 };
                        self.next = Next::Skip;
                    }
                }
                _ => self.push(c),
            }
            self.i += 1;
        }
        self.i = self.src.len();
        self.end_cmd(false);
        (self.cmds, self.subs)
    }

    /// `%USERPROFILE%`
    fn percent(&mut self) -> bool {
        let Some(len) = self.src[self.i + 1..].iter().position(|c| !(c.is_alphanumeric() || *c == '_')) else { return false };
        if len == 0 || self.src[self.i + 1 + len] != '%' {
            return false;
        }
        let name: String = self.src[self.i + 1..self.i + 1 + len].iter().collect();
        self.push(VAR);
        self.word.push_str(&name);
        self.push(END);
        self.i += len + 1;
        true
    }
}

fn lex(text: &str, ps: bool) -> (Vec<Cmd>, Vec<String>) {
    let src: Vec<char> = text.chars().take(MAX_SCAN).collect();
    let lexer = Lexer {
        src: &src,
        ps,
        i: 0,
        start: 0,
        word: String::new(),
        has: false,
        next: Next::Word,
        cmd: Cmd::default(),
        cmds: Vec::new(),
        subs: Vec::new(),
        waiting: Vec::new(),
    };
    lexer.run()
}

// ---------------------------------------------------------------- komutları yorumlama

/// Yeniden üretilen önbellekler: proje içinde silinmeleri uyarı sayılmaz (her seferinde uyarı çıkarsa okunmaz olur).
const CACHES: [&str; 9] = ["node_modules", "__pycache__", ".pytest_cache", ".mypy_cache", ".next", ".nuxt", ".svelte-kit", ".turbo", ".parcel-cache"];

struct Place {
    target: String,
    outside: Option<bool>,
    link: bool,
    /// Sistemin geçici klasörünün içinde (ama projede değil).
    temp: bool,
}

struct Scan<'a> {
    env: Env,
    roots: Vec<Root>,
    cwd: Option<String>,
    vars: HashMap<String, String>,
    stack: Vec<Option<String>>,
    link: ReadLink<'a>,
    out: Vec<Risk>,
}

/// Komutun adı: yolu ve uzantısı atılmış, küçük harf.
fn command_name(word: &str) -> String {
    let name = word.trim_start_matches(['{', '(']).rsplit(['/', '\\']).next().unwrap_or("").to_lowercase();
    [".exe", ".cmd", ".bat"].iter().find_map(|e| name.strip_suffix(e)).unwrap_or(&name).to_owned()
}

/// Unix seçenekleri: dosya adları ve seçenekler ayrı. `values`: değeri ayrı sözcük olan seçenekler.
fn operands<'w>(words: &'w [String], values: &[&str]) -> (Vec<&'w str>, Vec<&'w str>) {
    let (mut files, mut flags) = (Vec::new(), Vec::new());
    let mut i = 0;
    while i < words.len() {
        let w = words[i].as_str();
        if w == "--" {
            files.extend(words[i + 1..].iter().map(String::as_str));
            break;
        }
        if w.len() > 1 && w.starts_with('-') {
            flags.push(w);
            i += usize::from(values.contains(&w));
        } else {
            files.push(w);
        }
        i += 1;
    }
    (files, flags)
}

/// Seçeneğin değeri: `-o X`, `--output X`, `--output=X`.
fn option<'w>(words: &'w [String], names: &[&str]) -> Option<&'w str> {
    words.iter().enumerate().find_map(|(i, w)| {
        if names.contains(&w.as_str()) {
            return words.get(i + 1).map(String::as_str);
        }
        names.iter().filter(|n| n.starts_with("--")).find_map(|n| w.strip_prefix(n)?.strip_prefix('='))
    })
}

/// Kısa seçenek kümesinde harf var mı (`-rf` içinde `r`).
fn has_short(flags: &[&str], letter: char) -> bool {
    flags.iter().any(|f| !f.starts_with("--") && f.chars().skip(1).any(|c| c == letter))
}

#[derive(Default)]
struct PsArgs {
    files: Vec<String>,
    named: Vec<(&'static str, String)>,
    switches: Vec<&'static str>,
}

const PS_VALUES: [&str; 16] = [
    "path", "literalpath", "destination", "filepath", "value", "encoding", "filter", "include", "exclude", "itemtype", "type", "name", "newname",
    "erroraction", "inputobject", "delimiter",
];
const PS_SWITCHES: [&str; 9] = ["force", "recurse", "confirm", "whatif", "append", "nonewline", "noclobber", "passthru", "verbose"];

fn ps_args(words: &[String]) -> PsArgs {
    let mut out = PsArgs::default();
    let split = |w: &str| w.split(',').map(str::trim).filter(|p| !p.is_empty()).map(str::to_owned).collect::<Vec<_>>();
    let mut i = 0;
    while i < words.len() {
        let w = words[i].as_str();
        i += 1;
        let Some(flag) = w.strip_prefix('-').filter(|f| f.starts_with(|c: char| c.is_ascii_alphabetic())) else {
            out.files.extend(split(w));
            continue;
        };
        let (name, glued) = flag.split_once(':').map_or((flag, None), |(n, v)| (n, Some(v.to_owned())));
        let name = name.to_lowercase();
        let known = |list: &[&'static str]| list.iter().copied().find(|k| k.starts_with(&name));
        // PowerShell seçenekleri kısaltılabilir: -r, -rec; tek harf anahtar sayılır (-f, -r), "-p" yoldur.
        let switch = known(&PS_SWITCHES).filter(|_| name != "p");
        let value = if name == "ea" { Some("erroraction") } else { known(&PS_VALUES) };
        match (switch, value) {
            (Some(s), v) if name.len() == 1 || v.is_none() => {
                if !glued.is_some_and(|g| g.to_lowercase().ends_with("false")) {
                    out.switches.push(s);
                }
            }
            (_, Some(v)) => {
                let mut texts = glued.map_or_else(Vec::new, |g| split(&g));
                // "-Path a, b": virgül sürdükçe liste sürer.
                while texts.is_empty() || words.get(i - 1).is_some_and(|w| w.ends_with(',')) {
                    let Some(next) = words.get(i) else { break };
                    i += 1;
                    texts.extend(split(next));
                    if next.is_empty() {
                        break;
                    }
                }
                out.named.extend(texts.into_iter().map(|t| (v, t)));
            }
            _ => {}
        }
    }
    out
}

impl PsArgs {
    fn has(&self, switch: &str) -> bool {
        self.switches.contains(&switch)
    }
    fn get(&self, names: &[&str]) -> Vec<String> {
        self.named.iter().filter(|(n, _)| names.contains(n)).map(|(_, v)| v.clone()).collect()
    }
    /// Hedef dosyalar: `-Path`/`-LiteralPath`/`-FilePath`, yoksa ilk adsız değer.
    fn paths(&self) -> Vec<String> {
        let named = self.get(&["path", "literalpath", "filepath"]);
        if named.is_empty() { self.files.iter().take(1).cloned().collect() } else { named }
    }
    fn destination(&self) -> Vec<String> {
        let named = self.get(&["destination", "newname"]);
        if !named.is_empty() {
            return named;
        }
        let skip = usize::from(self.get(&["path", "literalpath"]).is_empty());
        self.files.get(skip..).and_then(<[String]>::last).cloned().into_iter().collect()
    }
}

impl Scan<'_> {
    fn add(&mut self, risk: Risk) {
        let risk = Risk { target: clip(&risk.target), part: clip(&risk.part), ..risk };
        if self.out.len() < MAX_RISKS && !self.out.iter().any(|r| r.kind == risk.kind && r.target == risk.target) {
            self.out.push(risk);
        }
    }

    fn expand(&self, text: &str) -> String {
        if !text.contains(VAR) {
            return text.to_owned();
        }
        let mut out = String::new();
        let mut rest = text;
        while let Some((before, after)) = rest.split_once(VAR) {
            out.push_str(before);
            let (name, tail) = after.split_once(END).unwrap_or((after, ""));
            let key = name.to_lowercase();
            let key = key.strip_prefix("env:").unwrap_or(&key);
            let known = self.vars.get(key).or_else(|| self.env.vars.get(key)).cloned();
            match known.or_else(|| (key == "pwd").then(|| self.cwd.clone()).flatten()) {
                Some(value) => out.push_str(&value),
                None => {
                    out.push('$');
                    out.push_str(name);
                }
            }
            rest = tail;
        }
        out + rest
    }

    /// Yolun gerçekte nereyi gösterdiği. `None`: dosya değil (NUL, /dev/null, $null).
    fn place(&self, text: &str) -> Option<Place> {
        let lower = text.trim().to_lowercase();
        if lower.is_empty() || lower == "$null" || lower == "nul" || lower == "-" || lower.starts_with("/dev/") || lower.starts_with("&") {
            return None;
        }
        let unknown = || Some(Place { target: text.trim().to_owned(), outside: None, link: false, temp: false });
        if text.contains('$') {
            return unknown();
        }
        let Some(path) = absolute(text, self.cwd.as_deref(), &self.env) else {
            return unknown().map(|p| Place { outside: text.trim().starts_with('/').then_some(true), ..p });
        };
        let real = real_path(&path, self.link);
        let inside = self.roots.iter().any(|r| under(&r.real, &real).is_some());
        // Projenin kendisi bağlantı olan bir klasörün altındaysa içindeki dosyalar bağlantı sayılmaz.
        let same = self.roots.iter().any(|r| under(&r.path, &path).is_some_and(|a| under(&r.real, &real).is_some_and(|b| a == b)));
        let link = !same && under(&path, &real).as_deref() != Some("");
        let temp = !inside && self.env.temps.iter().any(|t| absolute(t, None, &self.env).and_then(|t| under(&t, &real)).is_some_and(|rest| !rest.is_empty()));
        Some(Place { target: real, outside: (!self.roots.is_empty()).then_some(!inside), link, temp })
    }

    fn write(&mut self, path: &str, part: &str) {
        if let Some(p) = self.place(path)
            && (p.link || (p.outside == Some(true) && !p.temp))
        {
            self.add(Risk { kind: Kind::Write, bulk: false, target: p.target, outside: p.outside, link: p.link, part: part.to_owned() });
        }
    }

    fn delete<S: AsRef<str>>(&mut self, files: &[S], recursive: bool, part: &str) {
        if files.is_empty() {
            // Hedef önceki komuttan geliyor (`… | xargs rm -rf`, `… | Remove-Item`).
            return self.add(Risk { kind: Kind::Delete, bulk: true, target: String::new(), outside: None, link: false, part: part.to_owned() });
        }
        for file in files.iter().map(AsRef::as_ref) {
            let glob = file.contains(['*', '?']);
            let bulk = recursive || glob || files.len() > MANY;
            let Some(p) = self.place(file) else { continue };
            let name = p.target.rsplit('\\').next().unwrap_or("").to_lowercase();
            let cache = p.outside == Some(false) && !p.link && CACHES.contains(&name.as_str());
            if p.link || (!p.temp && !cache && (bulk || p.outside == Some(true))) {
                self.add(Risk { kind: Kind::Delete, bulk, target: p.target, outside: p.outside, link: p.link, part: part.to_owned() });
            }
        }
    }

    fn run(&mut self, text: &str, ps: bool, depth: u8) {
        if depth > MAX_DEPTH {
            return;
        }
        let (cmds, subs) = lex(text, ps);
        for cmd in cmds {
            match cmd.paren {
                Some(true) => self.stack.push(self.cwd.clone()),
                Some(false) => {
                    if let Some(cwd) = self.stack.pop() {
                        self.cwd = cwd;
                    }
                }
                None => {
                    let words: Vec<String> = cmd.words.iter().map(|w| self.expand(w)).collect();
                    if !self.assign(&cmd.words, &words, ps, depth, &cmd.part) {
                        self.command(&words, ps, cmd.piped, &cmd.part, depth);
                    }
                    for out in &cmd.out {
                        let out = self.expand(out);
                        self.write(&out, &cmd.part);
                    }
                    let shell = words.first().is_some_and(|w| matches!(command_name(w).as_str(), "bash" | "sh" | "zsh" | "dash" | "ksh"));
                    for body in cmd.heredoc.iter().filter(|_| shell) {
                        self.run(body, ps, depth + 1);
                    }
                }
            }
        }
        for sub in subs {
            let cwd = self.cwd.clone();
            self.run(&sub, ps, depth + 1);
            self.cwd = cwd;
        }
    }

    /// `X=değer` ve `$x = 'değer'`: sonraki komutlardaki `$x` çözülebilsin.
    fn assign(&mut self, raw: &[String], words: &[String], ps: bool, depth: u8, part: &str) -> bool {
        let Some(first) = raw.first() else { return false };
        if let Some((name, tail)) = first.strip_prefix(VAR).and_then(|r| r.split_once(END)) {
            let name = name.to_lowercase();
            let name = name.strip_prefix("env:").unwrap_or(&name).to_owned();
            let (value, rest) = match (tail, words.get(1).map(String::as_str)) {
                ("", Some("=")) => (words.get(2).cloned(), words.get(2..).unwrap_or_default()),
                (t, _) if t.starts_with('=') => (words[0].split_once('=').map(|(_, v)| v.to_owned()), &words[1..]),
                _ => return false,
            };
            if words.len() <= 3
                && let Some(value) = value
            {
                self.vars.insert(name, value);
            } else {
                self.command(rest, ps, false, part, depth);
            }
            return true;
        }
        let mut names = 0;
        for word in words {
            let Some((name, value)) = word.split_once('=') else { break };
            if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') || name.starts_with(|c: char| c.is_ascii_digit()) {
                break;
            }
            self.vars.insert(name.to_lowercase(), value.to_owned());
            names += 1;
        }
        if names > 0 {
            self.command(&words[names..], ps, false, part, depth);
        }
        names > 0
    }

    fn command(&mut self, words: &[String], ps: bool, piped: bool, part: &str, depth: u8) {
        let Some(first) = words.first() else { return };
        let name = command_name(first);
        let args = &words[1..];
        // Komutu başka bir komutla başlatanlar: asıl komut arkadadır.
        let skip_flags = |values: &[&str]| {
            let mut i = 0;
            while i < args.len() && (args[i].starts_with('-') || args[i].contains('=')) {
                i += 1 + usize::from(values.contains(&args[i].as_str()));
            }
            i.min(args.len())
        };
        match name.as_str() {
            "sudo" | "doas" | "env" | "nohup" | "time" | "command" | "builtin" | "exec" | "nice" | "stdbuf" | "wsl" | "npx" | "bunx" | "if" | "then" | "else"
            | "elif" | "do" | "while" | "until" | "!" | "try" | "finally" | "." => {
                // "time -p rm" ile "npx -p paket rimraf" farklı: değer alan seçenekler yalnız bu araçlarda.
                let values: &[&str] = if matches!(name.as_str(), "sudo" | "doas" | "env" | "nice" | "wsl" | "npx") { &["-u", "-g", "-n", "-d", "-p"] } else { &[] };
                let at = skip_flags(values);
                return self.command(&args[at..], ps, piped, part, depth);
            }
            "timeout" => {
                let at = skip_flags(&["-k", "-s"]) + 1;
                return self.command(args.get(at..).unwrap_or_default(), ps, piped, part, depth);
            }
            "pnpm" | "npm" | "yarn" if matches!(args.first().map(String::as_str), Some("exec" | "dlx" | "x")) => {
                let rest = if args.get(1).is_some_and(|a| a == "--") { &args[2..] } else { &args[1..] };
                return self.command(rest, ps, piped, part, depth);
            }
            "xargs" => {
                let at = skip_flags(&["-I", "-n", "-P", "-d", "-L", "-s", "-a", "-E"]);
                return self.command(&args[at..], ps, true, part, depth);
            }
            "bash" | "sh" | "zsh" | "dash" | "ksh" => {
                let at = args.iter().position(|a| a.starts_with('-') && !a.starts_with("--") && a.contains('c'));
                if let Some(script) = at.and_then(|i| args.get(i + 1)) {
                    self.nested(script, false, depth);
                }
                return;
            }
            "powershell" | "pwsh" => {
                let at = args.iter().position(|a| {
                    let a = a.to_lowercase();
                    a.len() > 1 && "-command".starts_with(&a)
                });
                // Seçeneksiz ilk değer de komuttur.
                let from = at.map(|i| i + 1).or_else(|| args.iter().position(|a| !a.starts_with('-')));
                if let Some(from) = from {
                    self.nested(&args[from.min(args.len())..].join(" "), true, depth);
                }
                return;
            }
            "cmd" => {
                if let Some(i) = args.iter().position(|a| matches!(a.to_lowercase().trim_start_matches('/'), "c" | "k")) {
                    self.nested(&args[i + 1..].join(" "), true, depth);
                }
                return;
            }
            "eval" => return self.nested(&args.join(" "), ps, depth),
            "iex" | "invoke-expression" => return self.nested(&args.iter().filter(|a| *a != "-Command").cloned().collect::<Vec<_>>().join(" "), true, depth),
            _ => {}
        }
        match name.as_str() {
            "cd" | "chdir" | "pushd" | "set-location" | "sl" | "push-location" => {
                let dir = args.iter().find(|a| !a.starts_with('-') && !a.eq_ignore_ascii_case("/d")).cloned().unwrap_or_else(|| "~".into());
                self.cwd = if dir.contains('$') || args.iter().any(|a| a == "-") { None } else { absolute(&dir, self.cwd.as_deref(), &self.env) };
            }
            "popd" | "pop-location" => self.cwd = None,
            "git" => self.git(args, part),
            "find" => self.find(args, part),
            "remove-item" | "ri" => self.ps_remove(args, piped, part),
            "rm" | "del" | "erase" | "rd" | "rmdir" if ps && !args.iter().any(|a| a.starts_with('/') && a.len() <= 3) => self.ps_remove(args, piped, part),
            "rm" | "unlink" | "shred" | "rimraf" | "del-cli" => {
                let (files, flags) = operands(args, &[]);
                // "-Force" gibi PowerShell adı harf kümesi değildir.
                let short: Vec<&str> = flags.iter().copied().filter(|f| !f.to_lowercase().starts_with("-fo")).collect();
                let recursive = name == "rimraf" || flags.contains(&"--recursive") || has_short(&short, 'r') || has_short(&short, 'R');
                if !files.is_empty() || piped {
                    self.delete(&files, recursive, part);
                }
            }
            "rmdir" | "rd" | "del" | "erase" => {
                let slash = |a: &str| a.starts_with('/') && a.trim_start_matches('/').len() <= 2 && !a.trim_start_matches('/').is_empty();
                let recursive = args.iter().any(|a| slash(a) && a.trim_start_matches('/').eq_ignore_ascii_case("s"));
                let files: Vec<&str> = args.iter().map(String::as_str).filter(|a| !slash(a) && !a.starts_with('-')).collect();
                // `/s` olmadan rmdir yalnız boş klasörü siler.
                if !files.is_empty() && (recursive || !name.starts_with('r')) {
                    self.delete(&files, recursive, part);
                }
            }
            "robocopy" => {
                let mirror = args.iter().any(|a| matches!(a.to_lowercase().trim_start_matches('/'), "mir" | "purge"));
                if let Some(to) = args.get(1).cloned() {
                    if mirror { self.delete(&[to], true, part) } else { self.write(&to, part) }
                }
            }
            "rsync" => {
                let (files, flags) = operands(args, &["-e", "--exclude", "--include", "--filter"]);
                // "sunucu:yol" uzak hedeftir, dosya yolu değil.
                if let Some(to) = files.last().filter(|t| files.len() > 1 && (is_drive(t) || !t.contains(':'))) {
                    if flags.iter().any(|f| f.starts_with("--delete")) { self.delete(&[*to], true, part) } else { self.write(to, part) }
                }
            }
            "set-content" | "sc" | "add-content" | "ac" | "clear-content" | "clc" | "out-file" | "tee-object" | "new-item" | "ni" | "export-csv" => {
                let a = ps_args(args);
                if !a.has("whatif") {
                    a.paths().iter().for_each(|p| self.write(p, part));
                }
            }
            "copy-item" | "cpi" | "copy" | "xcopy" => self.ps_copy(args, false, part),
            "move-item" | "mi" | "move" | "rename-item" | "rni" | "ren" => self.ps_copy(args, true, part),
            "cp" if ps => self.ps_copy(args, false, part),
            "mv" if ps => self.ps_copy(args, true, part),
            "cp" | "mv" | "install" | "ln" => {
                let (files, _) = operands(args, &["-t", "--target-directory", "-m", "-o", "-g", "-S"]);
                let into = option(args, &["-t", "--target-directory"]);
                let to = into.or_else(|| files.last().copied().filter(|_| files.len() > 1));
                to.into_iter().for_each(|p| self.write(p, part));
                // Taşıma kaynağı da değiştirir.
                if name == "mv" {
                    let from = files.len().saturating_sub(usize::from(into.is_none()));
                    files[..from].iter().for_each(|p| self.write(p, part));
                }
            }
            "tee" | "touch" | "mkdir" | "md" | "truncate" => {
                let (files, _) = operands(args, &["-m", "-s", "-d", "-r", "-t"]);
                files.iter().for_each(|p| self.write(p, part));
            }
            "sed" | "perl" => {
                let (files, flags) = operands(args, &["-e", "-f"]);
                if has_short(&flags, 'i') || flags.iter().any(|f| f.starts_with("--in-place")) {
                    let script = usize::from(!flags.iter().any(|f| matches!(*f, "-e" | "-f")) && name == "sed");
                    files.iter().skip(script).for_each(|p| self.write(p, part));
                }
            }
            "dd" => args.iter().filter_map(|a| a.strip_prefix("of=")).for_each(|p| self.write(p, part)),
            "curl" => option(args, &["-o", "--output", "--output-dir"]).into_iter().for_each(|p| self.write(p, part)),
            "wget" => option(args, &["-O", "--output-document", "-P", "--directory-prefix"]).into_iter().for_each(|p| self.write(p, part)),
            "tar" => option(args, &["-C", "--directory"]).into_iter().for_each(|p| self.write(p, part)),
            "unzip" => option(args, &["-d"]).into_iter().for_each(|p| self.write(p, part)),
            _ => {}
        }
    }

    /// İçteki komut metni; klasör değişikliği dışarı sızmaz.
    fn nested(&mut self, text: &str, ps: bool, depth: u8) {
        let cwd = self.cwd.clone();
        self.run(text, ps, depth + 1);
        self.cwd = cwd;
    }

    fn ps_remove(&mut self, args: &[String], piped: bool, part: &str) {
        let a = ps_args(args);
        let mut files = a.get(&["path", "literalpath"]);
        files.extend(a.files.iter().cloned());
        if !a.has("whatif") && (piped || !files.is_empty()) {
            self.delete(&files, a.has("recurse"), part);
        }
    }

    fn ps_copy(&mut self, args: &[String], moves: bool, part: &str) {
        let args: Vec<String> = args.iter().filter(|a| !(a.starts_with('/') && a.len() <= 3)).cloned().collect();
        let a = ps_args(&args);
        if a.has("whatif") {
            return;
        }
        a.destination().iter().for_each(|p| self.write(p, part));
        if moves {
            a.paths().iter().for_each(|p| self.write(p, part));
        }
    }

    fn find(&mut self, args: &[String], part: &str) {
        let end = args.iter().position(|a| a.starts_with('-') || a == "!" || a == "(").unwrap_or(args.len());
        let runs = |name: &str| matches!(name, "rm" | "unlink" | "shred");
        let deletes = args.iter().enumerate().any(|(i, a)| {
            a == "-delete" || (matches!(a.as_str(), "-exec" | "-execdir" | "-ok") && args[i + 1..].iter().take(2).any(|w| runs(&command_name(w))))
        });
        if deletes {
            let dirs = if end == 0 { vec![".".to_owned()] } else { args[..end].to_vec() };
            self.delete(&dirs, true, part);
        }
    }

    fn git(&mut self, args: &[String], part: &str) {
        // Alt komuttan önceki genel seçenekler.
        let mut i = 0;
        let mut dir = self.cwd.clone();
        while i < args.len() && args[i].starts_with('-') {
            if args[i] == "-C" {
                dir = args.get(i + 1).filter(|d| !d.contains('$')).and_then(|d| absolute(d, dir.as_deref(), &self.env));
            }
            i += 1 + usize::from(matches!(args[i].as_str(), "-C" | "-c" | "--git-dir" | "--work-tree" | "--namespace"));
        }
        let Some(sub) = args.get(i) else { return };
        let rest = &args[i + 1..];
        match sub.as_str() {
            "clean" => {
                let (files, flags) = operands(rest, &["-e", "--exclude"]);
                let dry = flags.contains(&"--dry-run") || has_short(&flags, 'n');
                if !dry && (flags.contains(&"--force") || has_short(&flags, 'f')) {
                    let here = std::mem::replace(&mut self.cwd, dir);
                    self.delete(if files.is_empty() { &["."][..] } else { &files[..] }, true, part);
                    self.cwd = here;
                }
            }
            "push" => {
                let (files, flags) = operands(rest, &["-o", "--push-option", "--repo", "--receive-pack", "--exec"]);
                let refs = files.get(1..).unwrap_or_default();
                let forced = flags.iter().any(|f| f.starts_with("--force") || *f == "--mirror") || has_short(&flags, 'f') || refs.iter().any(|r| r.starts_with('+'));
                if !forced || flags.contains(&"--dry-run") || has_short(&flags, 'n') {
                    return;
                }
                let remote = files.first().copied().unwrap_or("");
                let branch = |r: &str| {
                    let r = r.trim_start_matches('+');
                    let to = r.rsplit(':').next().unwrap_or(r);
                    to.strip_prefix("refs/heads/").unwrap_or(to).to_owned()
                };
                let names: Vec<String> = refs.iter().map(|r| branch(r)).filter(|b| !b.is_empty() && b != "HEAD").collect();
                let targets = if names.is_empty() { vec![remote.to_owned()] } else { names.iter().map(|n| format!("{remote}/{n}")).collect() };
                for target in targets {
                    self.add(Risk { kind: Kind::Push, bulk: false, target, outside: None, link: false, part: part.to_owned() });
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CWD: &str = r"C:\work\api";

    fn check(tool: &str, input: Value) -> Vec<Risk> {
        scan(tool, &input, CWD, None, &fake_link, &|_| None)
    }

    /// Sahte bağlantılar: diske bakılmaz.
    fn fake_link(path: &str) -> Option<String> {
        match path.to_lowercase().as_str() {
            r"c:\work\api\docs\notlar.md" => Some(r"C:\Users\ali\.araclar\settings.json".into()),
            r"c:\work\api\paylas" => Some(r"\\?\D:\ortak".into()),
            r"c:\work\api\ic" => Some("src".into()),
            r"c:\work\api\ag" => Some(r"\\?\UNC\sunucu\pay".into()),
            r"c:\work\api\dongu" => Some("dongu".into()),
            _ => None,
        }
    }

    fn bash(command: &str) -> Vec<Risk> {
        check("Bash", json!({ "command": command }))
    }
    fn ps(command: &str) -> Vec<Risk> {
        check("PowerShell", json!({ "command": command }))
    }
    /// "delete! C:\x" (dışarıda), "delete C:\work\api\x" (içeride), "delete? $x" (belirsiz).
    fn brief(risks: &[Risk]) -> Vec<String> {
        risks
            .iter()
            .map(|r| {
                let place = match r.outside {
                    Some(true) => "!",
                    Some(false) => "",
                    None if r.kind == Kind::Push => "",
                    None => "?",
                };
                format!("{}{place} {}", r.kind.as_str(), r.target)
            })
            .collect()
    }

    #[test]
    fn ordinary_commands_are_not_risky() {
        for command in [
            "pnpm test --filter api",
            "rm notlar.txt",
            "rm -f a.txt b.txt",
            "rm -rf node_modules",
            "rm -rf node_modules packages/web/.next",
            "git push",
            "git push -u origin main",
            "git clean -nfd",
            "echo merhaba > src/a.txt",
            "cargo build 2>&1 | tail -5",
            "ls > /dev/null 2>&1",
            "echo 'rm -rf /' ",
            "git commit -m \"rm -rf ve git push --force kaldırıldı\"",
            "# rm -rf ../x",
            "cp a.txt b.txt && mv b.txt src/",
            "sed -n 1,5p ../baska/a.txt",
            "cat ../baska/a.txt",
            "cat <<'EOF' > README.md\nrm -rf /\nEOF",
            "mkdir -p src/yeni && touch src/yeni/a.ts",
            "grep -rf desen .",
        ] {
            assert_eq!(brief(&bash(command)), Vec::<String>::new(), "{command}");
        }
        assert!(ps("Remove-Item .\\a.txt -Force").is_empty());
        assert!(ps("Remove-Item ..\\eski -Recurse -WhatIf").is_empty());
        assert!(ps("Get-ChildItem .. -Recurse > $null").is_empty());
    }

    #[test]
    fn bulk_delete_shows_the_full_target() {
        assert_eq!(brief(&bash("rm -rf ../eski-yedek")), [r"delete! C:\work\eski-yedek"]);
        assert_eq!(brief(&bash("rm -rf dist")), [r"delete C:\work\api\dist"]);
        assert_eq!(brief(&bash("rm -r -f 'iki kelime'")), [r"delete C:\work\api\iki kelime"]);
        assert_eq!(brief(&bash("rm --recursive /c/Users/ali/Belgeler")), [r"delete! C:\Users\ali\Belgeler"]);
        assert_eq!(brief(&bash("rm *.log")), [r"delete C:\work\api\*.log"]);
        assert_eq!(brief(&bash("rm -rf \"C:\\work\\x\"")), [r"delete! C:\work\x"]);
        assert_eq!(brief(&bash("rm a b c d e f")).len(), 6);
        assert_eq!(brief(&bash("rm ../tek.txt")), [r"delete! C:\work\tek.txt"]);
        assert!(!bash("rm ../tek.txt")[0].bulk && bash("rm -rf dist")[0].bulk);
        assert_eq!(brief(&bash("rm -rf /")), ["delete! /"]);
        assert_eq!(brief(&bash("echo x >> /etc/hosts")), ["write! /etc/hosts"]);
        assert_eq!(brief(&bash("rm -rf C:/")), [r"delete! C:\"]);
        assert_eq!(brief(&bash("rm -rf .")), [r"delete C:\work\api"]);
        assert_eq!(brief(&bash("rm -rf ../node_modules")), [r"delete! C:\work\node_modules"], "önbellek muafiyeti yalnız proje içinde");
    }

    #[test]
    fn delete_is_found_behind_other_commands() {
        for command in [
            "echo tamam\nrm -rf ../x",
            "pnpm build && rm -rf ../x",
            "sudo rm -rf ../x",
            "\\rm -rf ../x",
            "/usr/bin/rm -rf ../x",
            "bash -lc 'rm -rf ../x'",
            "bash -c \"cd .. && rm -rf x\"",
            "eval \"rm -rf ../x\"",
            "echo $(rm -rf ../x)",
            "echo \"`rm -rf ../x`\"",
            "cd .. && rm -rf x",
            "D=../x; rm -rf \"$D\"",
            "if true; then rm -rf ../x; fi",
            "npx rimraf ../x",
            "find ../x -name '*.ts' -delete",
            "find ../x -type f -exec rm {} \\;",
            "bash <<EOF\nrm -rf ../x\nEOF",
            "rm \\\n  -rf ../x",
            "powershell -NoProfile -Command \"Remove-Item -Recurse ..\\x\"",
            "cmd //c \"rmdir /s /q ..\\x\"",
            "FOO=1 rm -rf ../x",
        ] {
            assert_eq!(brief(&bash(command)), [r"delete! C:\work\x"], "{command}");
        }
        // Alt kabuktaki klasör değişikliği dışarı sızmaz.
        assert_eq!(brief(&bash("(cd .. && ls); rm -rf x")), [r"delete C:\work\api\x"]);
        assert_eq!(brief(&bash("git clean -fdx")), [r"delete C:\work\api"]);
        assert_eq!(brief(&bash("git -C ../x clean -fd")), [r"delete! C:\work\x"]);
    }

    #[test]
    fn unknown_targets_say_so() {
        assert_eq!(brief(&bash("rm -rf \"$HEDEF\"")), ["delete? $HEDEF"]);
        assert_eq!(brief(&bash("rm -rf $BUILD_DIR/*")), ["delete? $BUILD_DIR/*"], "boş değişkende kök silinebilir");
        assert_eq!(brief(&bash("ls | xargs rm -rf")), ["delete? "]);
        assert_eq!(brief(&bash("for d in a b; do rm -rf $d; done")), ["delete? $d"]);
        assert_eq!(brief(&bash("cd \"$X\" && rm -rf dist")), ["delete? dist"], "klasör bilinmiyor");
        assert_eq!(brief(&ps("Get-ChildItem ..\\x | Remove-Item -Recurse")), ["delete? "]);
    }

    #[test]
    fn powershell_deletes() {
        for command in [
            "Remove-Item ..\\x -Recurse -Force",
            "Remove-Item -Recurse -Force -Path ..\\x",
            "Remove-Item -LiteralPath '..\\x' -r",
            "ri ..\\x -rec",
            "rm -r -fo ..\\x",
            "$d = '..\\x'\nRemove-Item $d -Recurse",
            "cmd /c rmdir /s /q ..\\x",
            "if (Test-Path ..\\x) { Remove-Item ..\\x -Recurse }",
            "iex 'Remove-Item ..\\x -Recurse'",
            "Remove-Item `\n  ..\\x -Recurse",
        ] {
            assert_eq!(brief(&ps(command)), [r"delete! C:\work\x"], "{command}");
        }
        assert_eq!(brief(&ps("Remove-Item ..\\a, ..\\b -Recurse")), [r"delete! C:\work\a", r"delete! C:\work\b"]);
        assert_eq!(brief(&ps("Remove-Item \"C:\\work\\x\\\" -Recurse")), [r"delete! C:\work\x"], "PowerShell'de ters bölü kaçış değil");
    }

    #[test]
    fn writes_outside_the_project() {
        for command in [
            "echo x > ../a.txt",
            "echo x >> ../a.txt",
            "echo x &> ../a.txt",
            "echo x | tee ../a.txt",
            "cp b.txt ../a.txt",
            "mv b.txt ../a.txt",
            "mv ../a.txt b.txt",
            "sed -i 's/a/b/' ../a.txt",
            "curl -o ../a.txt https://ornek.test",
            "touch ../a.txt",
            "cat <<EOF > ../a.txt\nmerhaba\nEOF",
        ] {
            assert_eq!(brief(&bash(command)), [r"write! C:\work\a.txt"], "{command}");
        }
        for command in ["Set-Content ..\\a.txt 'x'", "'x' | Out-File -FilePath ..\\a.txt", "Copy-Item b.txt -Destination ..\\a.txt", "copy b.txt ..\\a.txt"] {
            assert_eq!(brief(&ps(command)), [r"write! C:\work\a.txt"], "{command}");
        }
        assert_eq!(brief(&check("Write", json!({ "file_path": r"C:\Users\ali\.bashrc", "content": "x" }))), [r"write! C:\Users\ali\.bashrc"]);
        assert!(check("Edit", json!({ "file_path": r"c:\WORK\api\src\a.ts" })).is_empty(), "harf büyüklüğü fark etmez");
        assert_eq!(brief(&check("Edit", json!({ "file_path": r"C:\work\api-2\a.ts" }))), [r"write! C:\work\api-2\a.ts"], "ad başı aynı komşu klasör");
        let patch = "*** Begin Patch\n*** Update File: src/a.rs\n@@\n*** Add File: ../b.md\n+z\n*** End Patch";
        assert_eq!(brief(&check("apply_patch", json!({ "command": patch }))), [r"write! C:\work\b.md"]);
    }

    #[test]
    fn temp_folder_is_not_outside_writing() {
        let temp = std::env::var("TEMP").unwrap();
        assert!(bash("echo x > /tmp/a.txt && rm -rf /tmp/deneme").is_empty());
        assert!(check("Write", json!({ "file_path": format!("{temp}\\a.txt") })).is_empty());
        assert_eq!(bash("rm -rf /tmp").len(), 1, "geçici klasörün kendisi");
    }

    #[test]
    fn forced_pushes() {
        for command in [
            "git push --force origin main",
            "git push -f origin main",
            "git push -uf origin main",
            "git push --force-with-lease origin main",
            "git push origin +main",
            "git push origin +HEAD:main",
            "git push --force origin HEAD:refs/heads/main",
            "git -C ../x -c a.b=c push --force origin main",
            "pnpm test && git push origin main --force",
        ] {
            assert_eq!(brief(&bash(command)), ["push origin/main"], "{command}");
        }
        assert_eq!(brief(&bash("git push --force")), ["push "]);
        assert_eq!(brief(&bash("git push -f origin HEAD")), ["push origin"]);
        assert_eq!(brief(&bash("git push --mirror yedek")), ["push yedek"]);
        assert!(bash("git push --force --dry-run origin main").is_empty());
    }

    #[test]
    fn each_risk_carries_its_own_part() {
        let risks = bash("pnpm build && rm -rf ../x && git push --force origin main");
        let parts: Vec<&str> = risks.iter().map(|r| r.part.as_str()).collect();
        assert_eq!(parts, ["rm -rf ../x", "git push --force origin main"]);
    }

    #[test]
    fn links_show_the_real_target() {
        let file = check("Edit", json!({ "file_path": r"C:\work\api\docs\notlar.md" }));
        assert_eq!(brief(&file), [r"write! C:\Users\ali\.araclar\settings.json"]);
        assert!(file[0].link);
        // Yolun ortasındaki klasör bağlantı.
        assert_eq!(brief(&bash("echo x > paylas/a/b.txt")), [r"write! D:\ortak\a\b.txt"]);
        assert_eq!(brief(&bash("rm -rf paylas/node_modules")), [r"delete! D:\ortak\node_modules"]);
        // Proje içini gösteren bağlantı: dışarıda değil ama gerçek hedef yazılır.
        let inner = check("Write", json!({ "file_path": "ic/a.ts" }));
        assert_eq!((inner[0].target.as_str(), inner[0].outside, inner[0].link), (r"C:\work\api\src\a.ts", Some(false), true));
        // Ağa çıkan bağlantı izlenmez, hedefi yazılır.
        assert_eq!(brief(&check("Write", json!({ "file_path": "ag/k/a.ts" }))), [r"write! \\sunucu\pay\k\a.ts"]);
        assert!(bash("echo x > dongu/a").is_empty(), "kendini gösteren bağlantı sonsuza gitmez");
    }

    #[test]
    fn project_under_a_link_is_still_the_project() {
        let link = |p: &str| (p.eq_ignore_ascii_case(r"C:\work")).then(|| r"D:\gercek".to_owned());
        let run = |path: &str| scan("Edit", &json!({ "file_path": path }), CWD, None, &link, &|_| None);
        assert!(run(r"C:\work\api\a.ts").is_empty());
        assert!(run(r"D:\gercek\api\a.ts").is_empty(), "aynı dosyanın gerçek yolu");
        assert_eq!(brief(&run(r"C:\work\x\a.ts")), [r"write! D:\gercek\x\a.ts"]);
    }

    #[test]
    fn project_folder_wins_over_a_subfolder_cwd() {
        let run = |project| scan("Write", &json!({ "file_path": r"C:\work\api\a.ts" }), r"C:\work\api\web", project, &|_| None, &|_| None);
        assert_eq!(run(None).len(), 1);
        assert!(run(Some(CWD)).is_empty());
    }

    #[test]
    fn junction_on_disk_is_resolved() {
        let base = std::env::temp_dir().join(format!("zodyvel-risk-{}", std::process::id()));
        let (project, outside) = (base.join("proje"), base.join("disari"));
        std::fs::create_dir_all(project.join(".git")).unwrap();
        std::fs::create_dir_all(project.join("alt")).unwrap();
        std::fs::create_dir_all(&outside).unwrap();
        let made = std::process::Command::new("cmd").args(["/c", "mklink", "/J"]).arg(project.join("bag")).arg(&outside).output().unwrap();
        assert!(made.status.success());
        let cwd = project.join("alt").to_str().unwrap().to_owned();
        let found = find("Write", &json!({ "file_path": project.join("bag\\a.txt").to_str().unwrap() }), &cwd, None);
        let plain = find("Write", &json!({ "file_path": project.join("b.txt").to_str().unwrap() }), &cwd, None);
        std::fs::remove_dir(project.join("bag")).unwrap();
        std::fs::remove_dir_all(&base).unwrap();
        assert_eq!(found.len(), 1);
        assert!(found[0].link && found[0].outside == Some(true));
        assert!(found[0].target.to_lowercase().ends_with(r"\disari\a.txt"), "{}", found[0].target);
        assert!(plain.is_empty(), "git kökü proje sayılır: {plain:?}");
    }

    #[test]
    fn value_round_trip_and_limits() {
        let risks = bash("rm -rf ../x; git push -f origin main");
        assert_eq!(from_value(Some(&to_value(&risks))), Some(risks));
        assert_eq!(from_value(None), None, "eski köprü");
        assert_eq!(from_value(Some(&json!([]))), Some(vec![]));
        assert_eq!(from_value(Some(&json!([{ "kind": "uydurma" }, 5]))), Some(vec![]));
        let many: String = (0..20).map(|i| format!("rm -rf ../x{i};")).collect();
        assert_eq!(bash(&many).len(), MAX_RISKS);
        assert!(bash(&format!("rm -rf ../{}", "x".repeat(5000)))[0].target.chars().count() <= MAX_FIELD + 1);
    }

    #[test]
    fn codex_command_array_and_odd_input() {
        assert_eq!(brief(&check("shell", json!({ "command": ["bash", "-lc", "rm -rf ../x"] }))), [r"delete! C:\work\x"]);
        for command in ["", "'", "\"", "$(", "`", "((((", "))))", "<<", ">", "rm -rf", "%", "@'", "\\", "a=", "$x =", "git", "git push", "${", "cmd /c", "find", "robocopy a"] {
            bash(command);
            ps(command);
        }
    }
}
