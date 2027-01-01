//! İşlemci sıcaklığı: Windows'un sıcaklık bölgeleri ("Thermal Zone Information" sayacı). Sürücü kurulmaz, yönetici izni gerekmez.
//!
//! Bölgeleri bilgisayarın üreticisi tanımlar, sayaçta hangisinin işlemci olduğu yazmaz: kimi hep aynı sayıyı verir, kimi
//! kasanın ya da pilin derecesidir. İşlemcininki iki yoldan bulunur:
//!
//! - Windows'un açılış kaydında işlemciyi koruduğu yazıyorsa (`trips.rs`) ya da adı "CPU" ise beklenmez: 65°'den sıcaksa
//!   ilk ölçümde gösterilir, serinse bir kez hızlı oynaması yeter (kasa ikisini de yapmaz). Hiç kıpırdamadığı görülürse bırakılır.
//! - Kayıt yoksa işlemci gibi davrandığı görülünce:
//!   1. 30-110° arasında,
//!   2. saniyeler içinde birkaç derece oynuyor ya da 65°'yi geçip en az 8° değişiyor (kasa ve pil ikisini de yapmaz),
//!   3. işlemci çok çalışırken az çalıştığı zamandan daha sıcak.
//!
//! Birden çoğu geçerse en sıcağı gösterilir. Geçen bölgenin adı bu bilgisayar için saklanır (`heat.json`), sonraki açılışta
//! beklenmez. Çekmece çoğu zaman birkaç saniye açık kaldığı için karar verilene kadar ölçümler de aynı dosyada birikir.
//! Hiçbiri geçmezse HWiNFO'ya sorulur (`hwinfo.rs`), o da yoksa derece yerine nedeni gönderilir (`NoTemp`).
//!
//! Sürekli ağır işte derece sabit kalır, güç sınırı yüzünden yük artınca biraz düşebilir bile. O sırada davranışından
//! tanınmaz; bilgisayar bir kez de dinlenirken görülünce birkaç ölçümde tanınır.

use std::collections::{BTreeMap, HashMap, VecDeque};
use std::ops::RangeInclusive;
use std::path::{Path, PathBuf};
use std::time::Instant;

use serde::{Deserialize, Serialize};
use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::System::Performance::{PDH_FMT_DOUBLE, PDH_HCOUNTER};
use windows::Win32::System::Registry::{HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ, RegGetValueW};
use windows::core::w;

use super::{Heat, NoTemp, Query, array, flatten, trips};
use crate::{debuglog, settings};

pub const FILE: &str = "heat.json";

// Dereceler ve yük 0,1'lik tam sayılarla tutulur: 76,0° = 760, %43,5 = 435.

/// Bunun dışındaki değer işlemci olamaz (kapalı, bozuk ya da sahte bölge).
const RANGE: RangeInclusive<i32> = 300..=1100;
/// İşlemci bu dereceden sonra kırmızı gösterilir.
const HOT: i32 = 950;
/// Bölge başına saklanan ölçüm: 2 saniyede bir, 4 dakikalık izleme. Masaüstü widget'ında da bölge aranırken 2 saniyede bir
/// okunur; bulununca ya da bu süre dolunca 10 saniyeye iner.
const KEEP: usize = 120;
/// Daha azıyla karar verilmez.
const MIN_POINTS: usize = 20;
/// Hızlı oynama: 10 saniye içinde en az 2°.
const QUICK_SECS: f64 = 10.5;
const QUICK: i32 = 20;
/// Kasa ve pil ne saniyeler içinde oynar ne de bu kadar ısınır. Bölge ikisinden birini yapmalı: hızlı oynamalarının toplamı
/// en az 8° ya da en sıcağı 65°'nin üstünde ve en soğuğuyla arası en az 8°.
const WARM: i32 = 650;
const CHANGE: i32 = 80;
/// Derece yükü birkaç saniye geriden izler: yük bu sürede yumuşatılır.
const SMOOTH_SECS: f64 = 10.0;
/// İki ölçüm ancak yükleri en az 10 puan ve dereceleri en az 4° farklıysa karşılaştırılır. Yavaş bir bölge saklanan
/// süre içinde bu kadar değişmez.
const LOAD_GAP: i32 = 100;
const DEGREE_GAP: i32 = 40;
const MIN_PAIRS: usize = 40;
/// Karşılaştırmaların en az bu yüzdesinde yükü fazla olan daha sıcak olmalı.
const AGREE: usize = 60;
/// Geçmiş bir bölge, yük bu kadar değişirken hiç kıpırdamıyorsa artık işe yaramıyordur: unutulur.
const STUCK_LOAD: i32 = 300;

/// Dereceyi gösteren bir yer varken durur; kalmayınca `close` ile bırakılır.
pub struct CpuHeat {
    name: Option<String>,
    counters: Option<Counters>,
    started: Instant,
    judge: Judge,
    file: Option<PathBuf>,
    /// Dosyadaki ölçümlerle karar verilmişti: bölgeler yeterince izlenmiş, hiç kıpırdamamış.
    settled: bool,
}

impl CpuHeat {
    pub fn open(file: Option<PathBuf>) -> Self {
        let name = cpu_name();
        let mut judge = file.as_deref().zip(name.as_deref()).and_then(|(file, cpu)| load(file, cpu)).unwrap_or_default();
        if judge.known.is_empty() {
            judge.guards = trips::guards().to_vec();
        }
        Self { name, counters: Counters::open(), started: Instant::now(), settled: judge.settled(), judge, file }
    }

    /// Windows'un verdiği ham ad: "AMD Ryzen 5 6600H with Radeon Graphics".
    pub fn name(&self) -> Option<String> {
        self.name.clone()
    }

    /// Şu anki derece, yoksa nedeni. `load`: işlemci kullanımı (%).
    pub fn read(&mut self, load: f64) -> Result<Heat, NoTemp> {
        let zones = self.counters.as_ref().ok_or(NoTemp::Missing)?.read();
        let known = self.judge.known.clone();
        let heat = self.judge.see(self.started.elapsed().as_secs_f64(), load, &zones);
        if self.judge.known != known {
            debuglog::line(format!("işlemci sıcaklığı: {} bölge kullanılıyor", self.judge.known.len()));
            self.save();
        }
        heat.ok_or_else(|| self.judge.why_none(&zones))
    }

    /// Görünüm kapandı. Bölge daha bulunmadıysa ölçümler sonraki açılışa saklanır; sabit bölgeninki bir kez yazılır, yoksa her
    /// açılışta yeniden "aranıyor" denirdi.
    pub fn close(self) {
        if self.judge.known.is_empty() && !self.judge.seen.is_empty() && !(self.settled && self.judge.settled()) {
            self.save();
        }
    }

    fn save(&self) {
        let (Some(file), Some(name)) = (&self.file, &self.name) else { return };
        if let Err(e) = write(file, name, &self.judge) {
            debuglog::line(format!("işlemci sıcaklığı: dosya yazılamadı: {:?}", e.kind()));
        }
    }
}

/// Bir bölgenin o anki değeri.
#[derive(Debug, PartialEq)]
struct Zone {
    name: String,
    /// 0,1 °C.
    degrees: i32,
    /// Windows bu bölge yüzünden işlemciyi yavaşlatıyor.
    limited: bool,
}

impl Zone {
    /// İşlemci olabilir: derecesi olası, adı başka parçayı söylemiyor.
    fn possible(&self) -> bool {
        RANGE.contains(&self.degrees) && !other_part(&self.name)
    }
}

/// Hangi bölgelerin işlemci olduğuna karar veren kısım. Windows'a hiçbir şey sormaz.
#[derive(Default)]
struct Judge {
    /// Geçen bölgelerin adları.
    known: Vec<String>,
    /// Windows'un kaydına göre işlemciyi koruyan bölgeler (`trips.rs`).
    guards: Vec<String>,
    seen: BTreeMap<String, Seen>,
    /// Son ölçümün anı (sn) ve yumuşatılmış yük. İlk ölçümden önce yok.
    load: Option<(f64, f64)>,
}

impl Judge {
    /// Yeni ölçümü işler, işlemcinin bölgelerinden en sıcağını döndürür. `at`: görünüm açılalı geçen saniye.
    fn see(&mut self, at: f64, load: f64, zones: &[Zone]) -> Option<Heat> {
        if self.load.is_none() && !zones.is_empty() {
            // BIOS güncellemesi bölgeleri değiştirmiş olabilir: artık olmayan ad unutulur.
            let exists = |name: &String| zones.iter().any(|z| z.name == *name);
            self.known.retain(exists);
            self.seen.retain(|name, _| exists(name));
        }
        let load = match self.load {
            Some((before, old)) => old + (load - old) * (1.0 - (-(at - before).max(0.0) / SMOOTH_SECS).exp()),
            None => load,
        };
        self.load = Some((at, load));
        for zone in zones.iter().filter(|z| z.possible()) {
            let guard = self.guards_cpu(&zone.name);
            let seen = self.seen.entry(zone.name.clone()).or_default();
            seen.add(at, (load * 10.0).round() as i32, zone.degrees);
            match self.known.iter().position(|name| *name == zone.name) {
                None if seen.follows() || (guard && seen.alive()) => self.known.push(zone.name.clone()),
                Some(index) if seen.stuck() => drop(self.known.remove(index)),
                _ => {}
            }
        }
        let shown = || zones.iter().filter(|z| z.possible() && (self.known.contains(&z.name) || self.likely(z)));
        let degrees = (shown().map(|z| z.degrees).max()? + 5) / 10;
        Some(Heat { degrees: degrees as u8, hot: degrees * 10 >= HOT || shown().any(|z| z.limited) })
    }

    /// Windows'un kaydına ya da adına göre işlemcinin bölgesi. Kayıttaki adın başı sayaçtakinden farklı olabilir.
    fn guards_cpu(&self, zone: &str) -> bool {
        let own = own_name(zone);
        own.to_ascii_uppercase().contains("CPU") || self.guards.iter().any(|guard| own_name(guard).eq_ignore_ascii_case(own))
    }

    /// Kıpırdadığı daha görülmedi ama işlemciyi koruyor ve kasa olamayacak kadar sıcak: beklenmeden gösterilir.
    fn likely(&self, zone: &Zone) -> bool {
        zone.degrees >= WARM && self.guards_cpu(&zone.name) && !self.seen.get(&zone.name).is_some_and(Seen::stuck)
    }

    /// İzlenecek bir şey kalmadı: her bölge yeterince izlendi, hiçbiri kıpırdamadı.
    fn settled(&self) -> bool {
        !self.seen.is_empty() && self.seen.values().all(|seen| seen.full() && !seen.moves())
    }

    /// Derece neden yok: yeterince izlenmemiş bölge varsa aranıyor.
    fn why_none(&self, zones: &[Zone]) -> NoTemp {
        let watched = |z: &Zone| self.seen.get(&z.name).is_some_and(Seen::full);
        if zones.iter().any(|z| z.possible() && !watched(z)) { NoTemp::Searching } else { NoTemp::Missing }
    }
}

/// Bir ölçüm: yük, derece ve o ölçümde biten hızlı oynama (yoksa 0).
type Point = (i32, i32, i32);

/// Bir bölge hakkında görülenler.
#[derive(Default)]
struct Seen {
    points: VecDeque<Point>,
    /// Son 10 saniyenin dereceleri (an, derece). Saklanmaz: çekmece kapalıyken ne olduğu bilinmez.
    recent: Vec<(f64, i32)>,
}

impl Seen {
    fn add(&mut self, at: f64, load: i32, degrees: i32) {
        self.points.push_back((load, degrees, 0));
        while self.points.len() > KEEP {
            self.points.pop_front();
        }
        self.recent.retain(|(then, _)| at - then <= QUICK_SECS);
        let far = self.recent.iter().map(|(_, before)| (degrees - before).abs()).max().unwrap_or(0);
        if far >= QUICK.max(2 * self.step())
            && let Some(last) = self.points.back_mut()
        {
            last.2 = far;
            self.recent.clear();
        }
        self.recent.push((at, degrees));
    }

    /// Görülen en küçük değişim (hiç değişmediyse 0). Kimi bölge 2 ya da 5° atlayarak ölçer: onda tek adım hız sayılmaz.
    fn step(&self) -> i32 {
        self.points.iter().zip(self.points.iter().skip(1)).map(|(a, b)| (a.1 - b.1).abs()).filter(|d| *d > 0).min().unwrap_or(0)
    }

    fn moves(&self) -> bool {
        self.step() > 0
    }

    /// Karar için yeterince izlendi.
    fn full(&self) -> bool {
        self.points.len() >= KEEP
    }

    /// Kasa bunu yapmaz: bir kez hızlı oynadı ya da sıcakken kıpırdadı.
    fn alive(&self) -> bool {
        self.points.iter().any(|p| p.2 > 0) || (self.moves() && self.points.iter().any(|p| p.1 >= WARM))
    }

    /// Kasa ya da pil olamayacak kadar hareketli ya da sıcak.
    fn lively(&self) -> bool {
        let degrees = || self.points.iter().map(|p| p.1);
        let (max, min) = (degrees().max().unwrap_or(0), degrees().min().unwrap_or(0));
        self.points.iter().map(|p| p.2).sum::<i32>() >= CHANGE || (max >= WARM && max - min >= CHANGE)
    }

    /// İşlemci gibi davranıyor: yük fazlayken daha sıcak.
    fn follows(&self) -> bool {
        if self.points.len() < MIN_POINTS || !self.lively() {
            return false;
        }
        let (mut pairs, mut hotter) = (0usize, 0usize);
        for (i, a) in self.points.iter().enumerate() {
            for b in self.points.iter().skip(i + 1) {
                if (a.0 - b.0).abs() >= LOAD_GAP && (a.1 - b.1).abs() >= DEGREE_GAP {
                    pairs += 1;
                    hotter += usize::from((a.0 > b.0) == (a.1 > b.1));
                }
            }
        }
        pairs >= MIN_PAIRS && hotter * 100 >= pairs * AGREE
    }

    /// Yük çok değiştiği hâlde uzun süredir hep aynı sayı.
    fn stuck(&self) -> bool {
        let loads = || self.points.iter().map(|p| p.0);
        let varied = loads().max().unwrap_or(0) - loads().min().unwrap_or(0) >= STUCK_LOAD;
        self.full() && !self.moves() && varied
    }
}

/// Adın son parçası: "\_TZ.THRM" ve "ACPI\ThermalZone\THRM" aynı bölgedir.
fn own_name(zone: &str) -> &str {
    zone.rsplit(['.', '\\']).next().unwrap_or(zone)
}

/// Adı işlemciden başka bir parçayı söyleyen bölge ("\_TZ.GFXZ" ekran kartı, "\_TZ.BATZ" pil).
fn other_part(name: &str) -> bool {
    const PARTS: &[&str] = &[
        "GFX", "GPU", "VGA", "BAT", "CHG", "PCH", "SKN", "SKIN", "EXT", "LOC", "AMB", "DIMM", "DDR", "MEM", "SSD", "NVM", "VRM",
        "WLAN", "WIFI",
    ];
    let own = own_name(name).to_ascii_uppercase();
    PARTS.iter().any(|part| own.contains(part))
}

struct Counters {
    query: Query,
    degrees: PDH_HCOUNTER,
    limit: Option<PDH_HCOUNTER>,
}

impl Counters {
    fn open() -> Option<Self> {
        let query = Query::open()?;
        let degrees = query.add(w!("\\Thermal Zone Information(*)\\High Precision Temperature"))?;
        let limit = query.add(w!("\\Thermal Zone Information(*)\\% Passive Limit"));
        Some(Self { query, degrees, limit })
    }

    fn read(&self) -> Vec<Zone> {
        if !self.query.collect() {
            return Vec::new();
        }
        let list = |counter| flatten(&array(counter, PDH_FMT_DOUBLE));
        zones_from(list(self.degrees), &self.limit.map(list).unwrap_or_default().into_iter().collect())
    }
}

/// Sayaçlardan bölgeler: derece 0,1 Kelvin birimindedir; sınır 100'den azsa Windows yavaşlatıyordur (0: bölge bildirmiyor).
fn zones_from(degrees: Vec<(String, f64)>, limits: &HashMap<String, f64>) -> Vec<Zone> {
    degrees
        .into_iter()
        .map(|(name, kelvin)| Zone {
            limited: limits.get(&name).is_some_and(|limit| (1.0..100.0).contains(limit)),
            degrees: (kelvin - 2732.0).round() as i32,
            name,
        })
        .collect()
}

#[derive(Deserialize, Serialize)]
struct Saved {
    /// Dosya başka bilgisayara taşınırsa öğrenilenler orada geçmez.
    cpu: String,
    #[serde(default)]
    zones: Vec<String>,
    #[serde(default)]
    seen: BTreeMap<String, VecDeque<Point>>,
}

fn load(file: &Path, cpu: &str) -> Option<Judge> {
    let saved: Saved = serde_json::from_slice(&std::fs::read(file).ok()?).ok()?;
    if saved.cpu != cpu {
        return None;
    }
    // Dosya elle değiştirilmiş olabilir: olmayacak değerler atılır.
    let sane = |p: &Point| (0..=1000).contains(&p.0) && RANGE.contains(&p.1) && (0..=800).contains(&p.2);
    let seen = |points: VecDeque<Point>| Seen { points: points.into_iter().filter(sane).collect(), recent: Vec::new() };
    let seen = saved.seen.into_iter().map(|(name, points)| (name, seen(points))).collect();
    Some(Judge { known: saved.zones, seen, ..Judge::default() })
}

/// Bölge bulunduysa yalnız adı yazılır, ölçümler artık gerekmez.
fn write(file: &Path, cpu: &str, judge: &Judge) -> std::io::Result<()> {
    let seen = judge.seen.iter().filter(|_| judge.known.is_empty());
    let saved = Saved {
        cpu: cpu.to_owned(),
        zones: judge.known.clone(),
        seen: seen.map(|(name, seen)| (name.clone(), seen.points.clone())).collect(),
    };
    settings::write_whole(file, &serde_json::to_vec(&saved)?)
}

/// Windows kaydındaki işlemci adı, kenar boşlukları atılmış.
fn cpu_name() -> Option<String> {
    let mut buf = [0u16; 128];
    let mut size = size_of_val(&buf) as u32;
    let status = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            w!("HARDWARE\\DESCRIPTION\\System\\CentralProcessor\\0"),
            w!("ProcessorNameString"),
            RRF_RT_REG_SZ,
            None,
            Some(buf.as_mut_ptr().cast()),
            Some(&mut size),
        )
    };
    let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    let name = String::from_utf16_lossy(&buf[..len]).trim().to_owned();
    (status == ERROR_SUCCESS && !name.is_empty()).then_some(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Gerçek bir dizüstünün kaydı, 2 saniyede bir: işlemci kullanımı (%) ve işlemci bölgesinin derecesi. Zor bir örnek: bölge
    /// yükü gecikmeyle izliyor, tek tek bakınca ilişki zayıf.
    const REAL: [(u8, u8); 80] = [
        (40, 73), (35, 73), (28, 73), (21, 73), (24, 73), (26, 73), (23, 73), (27, 74), (26, 74), (37, 74), (25, 74), (27, 73),
        (24, 73), (37, 73), (22, 73), (22, 72), (21, 72), (26, 72), (26, 72), (24, 71), (27, 71), (20, 71), (38, 71), (22, 70),
        (24, 70), (26, 70), (34, 70), (48, 69), (36, 69), (42, 69), (45, 69), (31, 73), (45, 73), (27, 73), (29, 73), (32, 71),
        (36, 71), (37, 71), (18, 71), (17, 71), (20, 71), (30, 71), (24, 71), (41, 71), (25, 71), (23, 71), (35, 71), (25, 72),
        (18, 72), (24, 72), (29, 72), (21, 70), (23, 70), (27, 70), (26, 70), (45, 70), (47, 70), (61, 70), (30, 70), (26, 73),
        (23, 73), (19, 73), (25, 73), (46, 70), (51, 70), (43, 70), (51, 70), (74, 73), (63, 73), (38, 73), (47, 73), (35, 74),
        (42, 74), (38, 74), (47, 74), (90, 73), (78, 73), (63, 73), (78, 73), (66, 73),
    ];
    const CPU: &str = "AMD Ryzen 5 6600H with Radeon Graphics";

    fn zone(name: &str, degrees: i32) -> Zone {
        Zone { name: name.into(), degrees, limited: false }
    }

    /// Bölgeyi baştan izler; kaçıncı ölçümde işlemci sayıldığını döndürür.
    fn learned_after(name: &str, samples: impl IntoIterator<Item = (f64, i32)>) -> Option<usize> {
        let mut judge = Judge::default();
        let mut shown = |i: usize, load, degrees| judge.see(i as f64 * 2.0, load, &[zone(name, degrees)]).is_some();
        samples.into_iter().enumerate().find(|&(i, (load, degrees))| shown(i, load, degrees)).map(|(i, _)| i + 1)
    }

    /// Gerçek yük, uzun izleme için art arda.
    fn loads() -> impl Iterator<Item = f64> {
        REAL.iter().map(|p| f64::from(p.0)).cycle().take(400)
    }

    /// Yükü `lag` saniye gecikmeyle izleyen bölge: %0'da `base`, %100'de `base + gain` derece; `step` derece atlayarak ölçer.
    fn lagging(base: f64, gain: f64, lag: f64, step: f64) -> impl Iterator<Item = (f64, i32)> {
        let mut now = base + gain * f64::from(REAL[0].0) / 100.0;
        loads().map(move |load| {
            now += (base + gain * load / 100.0 - now) * (1.0 - (-2.0 / lag).exp());
            (load, ((now / step).round() * step * 10.0) as i32)
        })
    }

    #[test]
    fn real_cpu_zone_is_learned() {
        let samples = REAL.iter().map(|&(load, degrees)| (f64::from(load), i32::from(degrees) * 10));
        assert!(learned_after("\\_TZ.THRM", samples).is_some_and(|n| n > MIN_POINTS));
    }

    #[test]
    fn a_zone_that_follows_the_load_is_learned_in_two_minutes() {
        assert!(learned_after("\\_TZ.TZ00", lagging(45.0, 45.0, 8.0, 1.0)).is_some_and(|n| n <= 60));
        assert!(learned_after("\\_TZ.TZ00", lagging(45.0, 45.0, 8.0, 2.0)).is_some_and(|n| n <= 60), "2° atlayan bölge");
    }

    #[test]
    fn a_zone_too_hot_for_the_case_needs_no_quick_changes() {
        // Ölçümler dakikada bir: hızlı oynama görülemez.
        let learned = |base: f64, gain: f64| {
            let mut judge = Judge::default();
            let degrees = |load: f64| ((base + gain * load / 100.0) * 10.0) as i32;
            loads().enumerate().any(|(i, load)| judge.see(i as f64 * 60.0, load, &[zone("A", degrees(load))]).is_some())
        };
        assert!(learned(50.0, 40.0));
        assert!(!learned(30.0, 20.0), "kasa da yükle birlikte ısınır");
    }

    #[test]
    fn a_zone_held_flat_by_constant_work_is_learned_after_a_rest() {
        // Gerçek bir dizüstü yarım saat ağır işte 71-76° arasında kaldı ve yük artınca hafifçe soğudu (güç sınırı).
        let mut judge = Judge::default();
        let mut see = |i: usize, load: f64, degrees| judge.see(i as f64 * 2.0, load, &[zone("A", degrees)]).is_some();
        assert!(!loads().enumerate().any(|(i, load)| see(i, load, (75 - load as i32 / 20) * 10)), "sabitken tanınmaz");
        assert!((400..420).any(|i| see(i, 5.0, 600)), "dinlenince tanınır");
    }

    #[test]
    fn fake_and_slow_zones_are_never_shown() {
        assert_eq!(learned_after("\\_TZ.TZ01", loads().map(|l| (l, 480))), None, "hep aynı sayı");
        assert_eq!(learned_after("\\_TZ.TZ01", loads().zip([480, 490].into_iter().cycle())), None, "tek adım titreme");
        assert_eq!(learned_after("\\_TZ.TZ01", lagging(40.0, 45.0, 180.0, 1.0)), None, "kasa");
        assert_eq!(learned_after("\\_TZ.TZ01", lagging(30.0, 15.0, 600.0, 1.0)), None, "pil");
        assert_eq!(learned_after("\\_TZ.TZ01", loads().map(|l| (l, 900 - l as i32 * 4))), None, "yük artınca soğuyor");
        assert_eq!(learned_after("\\_TZ.TZ01", lagging(0.0, 25.0, 8.0, 1.0)), None, "30° altı");
        assert_eq!(learned_after("\\_TZ.TZ01", lagging(115.0, 45.0, 8.0, 1.0)), None, "110° üstü");
    }

    #[test]
    fn zones_named_after_other_parts_are_skipped() {
        for name in ["\\_TZ.GFXZ", "\\_TZ.BATZ", "\\_TZ.EXTZ", "\\_SB.PCI0.LPCB.EC0.SKNZ", "\\_tz.pchz"] {
            assert_eq!(learned_after(name, lagging(45.0, 45.0, 8.0, 1.0)), None, "{name}");
        }
        for name in ["\\_TZ.THRM", "\\_TZ.CPUZ", "\\_TZ.TZ00", "\\_SB.PCI0.BATC.TZ01", "ACPI\\ThermalZone\\THM0"] {
            assert!(!other_part(name), "{name}");
        }
    }

    fn knowing(names: &[&str]) -> Judge {
        Judge { known: names.iter().map(|n| n.to_string()).collect(), ..Default::default() }
    }

    fn guarded(names: &[&str]) -> Judge {
        Judge { guards: names.iter().map(|n| n.to_string()).collect(), ..Default::default() }
    }

    #[test]
    fn the_zone_guarding_the_cpu_is_shown_at_the_first_reading() {
        // Gerçek bir dizüstünde çekmecenin ilk 16 saniyesi: yük değişiyor, derece neredeyse sabit.
        let real = [(27.3, 780), (36.9, 780), (37.9, 780), (41.8, 770), (47.0, 770), (95.3, 770), (90.9, 770), (91.4, 770)];
        let mut judge = guarded(&["ACPI\\ThermalZone\\THRM"]);
        for (i, (load, degrees)) in real.into_iter().enumerate() {
            let zones = [zone("\\_TZ.THRM", degrees), zone("\\_TZ.TZ01", 200)];
            assert_eq!(judge.see(i as f64 * 2.0, load, &zones), Some(Heat { degrees: (degrees / 10) as u8, hot: false }));
        }
        assert_eq!(judge.known, ["\\_TZ.THRM"], "kıpırdayınca adı saklanır");
        assert_eq!(learned_after("\\_TZ.THRM", real), None, "kayıt olmasa bu sürede tanınmazdı");
        assert_eq!(learned_after("\\_TZ.CPUZ", real), Some(1), "adı CPU olan da beklemez");
    }

    #[test]
    fn a_cool_guard_waits_for_one_quick_change() {
        let mut judge = guarded(&["A"]);
        let mut see = |at: f64, degrees| judge.see(at, 20.0, &[zone("A", degrees)]).is_some();
        assert!(!see(0.0, 480) && !see(20.0, 490) && !see(40.0, 480), "kasa da birer derece oynar");
        assert!(see(44.0, 500));
        assert!(see(60.0, 500), "artık biliniyor");

        // Sınırı yüksek yazılmış ama kasayı ölçen bölge.
        let mut case = guarded(&["A"]);
        let mut shown = |i: usize, load, degrees| case.see(i as f64 * 2.0, load, &[zone("A", degrees)]).is_some();
        assert!(!lagging(30.0, 20.0, 600.0, 1.0).enumerate().any(|(i, (load, degrees))| shown(i, load, degrees)));
        let mut card = guarded(&["\\_TZ.GFXZ"]);
        assert_eq!(card.see(0.0, 20.0, &[zone("\\_TZ.GFXZ", 800)]), None, "adı ekran kartı");
    }

    #[test]
    fn a_guard_that_never_moves_is_dropped_for_good() {
        let dir = std::env::temp_dir().join(format!("zodyvel-sabit-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join(FILE);
        let open = || Judge { guards: vec!["A".into()], ..load(&file, CPU).unwrap_or_default() };
        let fake = [zone("A", 700)];
        let samples: Vec<_> = loads().take(200).collect();
        // Çekmece her seferinde 40 saniye açık kalıyor.
        let shown = samples.chunks(20).map(|opening| {
            let mut judge = open();
            let mut see = |(i, load): (usize, &f64)| judge.see(i as f64 * 2.0, *load, &fake).is_some();
            let shown = opening.iter().enumerate().map(&mut see).filter(|shown| *shown).count();
            write(&file, CPU, &judge).unwrap();
            shown
        });
        assert_eq!(shown.sum::<usize>(), KEEP - 1, "4 dakika hiç kıpırdamadı");
        let mut judge = open();
        assert_eq!(judge.see(0.0, 20.0, &fake), None);
        assert_eq!(judge.why_none(&fake), NoTemp::Missing);
        judge.see(2.0, 20.0, &[zone("A", 720)]);
        assert_eq!(judge.known, ["A"], "gerçekten ölçmeye başladı");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_fixed_zone_is_searched_only_once() {
        let dir = std::env::temp_dir().join(format!("zodyvel-aranan-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join(FILE);
        // Çekmece bir kez uzun açık kaldı, sonra birer ölçümlük açılışlar.
        let open = |times: usize| {
            let judge = load(&file, CPU).unwrap_or_default();
            let (settled, started) = (judge.settled(), Instant::now());
            let mut heat = CpuHeat { name: Some(CPU.into()), counters: None, started, judge, file: Some(file.clone()), settled };
            let zones = [zone("A", 480)];
            for i in 0..times {
                heat.judge.see(i as f64 * 2.0, 20.0, &zones);
            }
            let why = heat.judge.why_none(&zones);
            heat.close();
            why
        };
        assert_eq!(open(KEEP - 20), NoTemp::Searching);
        assert_eq!(open(30), NoTemp::Missing);
        let written = std::fs::metadata(&file).unwrap().modified().unwrap();
        assert_eq!([open(1), open(1)], [NoTemp::Missing; 2], "bir daha aranmaz");
        assert_eq!(std::fs::metadata(&file).unwrap().modified().unwrap(), written, "boşuna yazılmaz");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_reason_is_sent_when_there_is_no_degree() {
        let zones = [zone("A", 480), zone("B", 200), zone("\\_TZ.GFXZ", 600)];
        let mut judge = Judge::default();
        assert_eq!(judge.see(0.0, 20.0, &zones), None);
        assert_eq!(judge.why_none(&zones), NoTemp::Searching);
        assert_eq!(judge.why_none(&zones[1..]), NoTemp::Missing, "işlemci olabilecek bölge yok");
        assert_eq!(judge.why_none(&[]), NoTemp::Missing, "hiç bölge yok");
        for i in 1..KEEP {
            assert_eq!(judge.why_none(&zones), NoTemp::Searching);
            judge.see(i as f64 * 2.0, 20.0, &zones);
        }
        assert_eq!(judge.why_none(&zones), NoTemp::Missing, "yeterince izlendi");
    }

    #[test]
    fn hottest_known_zone_is_shown() {
        let mut judge = knowing(&["A", "B"]);
        let heat = |degrees| Some(Heat { degrees, hot: false });
        assert_eq!(judge.see(0.0, 20.0, &[zone("A", 614), zone("B", 655), zone("C", 900)]), heat(66));
        assert_eq!(judge.see(2.0, 20.0, &[zone("A", 614), zone("B", 0)]), heat(61), "okunmayan bölge atlanır");
        assert_eq!(judge.see(4.0, 20.0, &[]), None);
        assert_eq!(judge.see(6.0, 20.0, &[zone("A", 614), zone("B", 655)]), heat(66), "bir okuma boş geldi diye unutulmaz");
    }

    #[test]
    fn red_at_95_degrees_or_when_windows_slows_the_cpu() {
        let mut judge = knowing(&["A"]);
        let mut hot = |degrees, limited| judge.see(0.0, 20.0, &[Zone { name: "A".into(), degrees, limited }]).unwrap().hot;
        assert!(!hot(944, false));
        assert!(hot(945, false), "95° yazıyorsa kırmızı");
        assert!(hot(700, true));
    }

    #[test]
    fn a_known_zone_is_forgotten_when_it_freezes_or_disappears() {
        let mut judge = knowing(&["A"]);
        let shown = loads().enumerate().take_while(|(i, load)| judge.see(*i as f64 * 2.0, *load, &[zone("A", 480)]).is_some()).count();
        assert!(shown >= KEEP - 1, "hemen vazgeçilmez");
        assert!(judge.known.is_empty());

        let mut idle = knowing(&["A"]);
        assert!((0..400).all(|i| idle.see(f64::from(i) * 2.0, 5.0, &[zone("A", 480)]).is_some()), "yük değişmiyorsa derece de değişmez");

        let mut renamed = knowing(&["A"]);
        renamed.see(0.0, 20.0, &[zone("B", 480)]);
        assert!(renamed.known.is_empty());
    }

    #[test]
    fn counters_become_degrees() {
        let limits = HashMap::from([("A".to_owned(), 100.0), ("B".to_owned(), 60.0), ("C".to_owned(), 0.0)]);
        let zones = zones_from(vec![("A".into(), 3452.0), ("B".into(), 3452.0), ("C".into(), 0.0), ("D".into(), 2932.0)], &limits);
        assert_eq!(zones, [zone("A", 720), Zone { limited: true, ..zone("B", 720) }, zone("C", -2732), zone("D", 200)]);
    }

    #[test]
    fn short_openings_add_up_in_the_file() {
        let dir = std::env::temp_dir().join(format!("zodyvel-sicaklik-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join(FILE);
        assert!(load(&file, CPU).is_none());

        // Çekmece her seferinde 8 saniye açık kalıyor.
        let samples: Vec<_> = lagging(45.0, 45.0, 8.0, 1.0).take(100).collect();
        let openings = samples.chunks(4).take_while(|opening| {
            let mut judge = load(&file, CPU).unwrap_or_default();
            for (i, &(load, degrees)) in opening.iter().enumerate() {
                judge.see(i as f64 * 2.0, load, &[zone("\\_TZ.THRM", degrees), zone("\\_TZ.TZ01", 480)]);
            }
            write(&file, CPU, &judge).unwrap();
            judge.known.is_empty()
        });
        assert!((4..24).contains(&openings.count()), "birkaç açılışta öğrenilir");
        let text = std::fs::read_to_string(&file).unwrap();
        assert_eq!(text, format!(r#"{{"cpu":"{CPU}","zones":["\\_TZ.THRM"],"seen":{{}}}}"#), "bulununca yalnız ad kalır");

        // Sonraki açılışta ilk ölçümde derece var; başka işlemcide baştan öğrenilir.
        let mut next = load(&file, CPU).unwrap();
        assert_eq!(next.see(0.0, 10.0, &[zone("\\_TZ.THRM", 580)]), Some(Heat { degrees: 58, hot: false }));
        assert!(load(&file, "Intel(R) Core(TM) i7-12700H").is_none());

        let edited = r#""seen":{"A":[[100,500,0],[-5,500,0],[100,9999,0],[100,500,2147483647]]}"#;
        std::fs::write(&file, format!(r#"{{"cpu":"{CPU}",{edited}}}"#)).unwrap();
        assert_eq!(load(&file, CPU).unwrap().seen["A"].points, [(100, 500, 0)], "olmayacak değerler atılır");
        std::fs::write(&file, "{").unwrap();
        assert!(load(&file, CPU).is_none(), "bozuk dosya");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Bu bilgisayarın gerçek bölgelerini okur (yalnız yazdırır: her bilgisayarda bölge olmayabilir).
    #[test]
    fn real_zones_are_readable() {
        println!("bölgeler={:?}", Counters::open().map(|c| c.read()));
        let name = cpu_name().expect("işlemci adı kayıtta olmalı");
        println!("işlemci={name}");
        assert_eq!(name, name.trim());
    }
}
