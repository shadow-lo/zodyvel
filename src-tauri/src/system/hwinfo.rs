//! İşlemci sıcaklığı, ikinci yol: kullanıcının kendi açtığı HWiNFO. Yalnız Windows'un bölgelerinden (`zones.rs`) derece
//! çıkmayınca sorulur; işlemcinin kendi sensörünü verir.
//!
//! HWiNFO, "Shared Memory Support" açıkken ölçümlerini bilgisayar içinde ortak bir belleğe yazar. Zodyvel onu yalnız okur:
//! program kurmaz, başlatmaz, ağa çıkmaz, yönetici izni istemez. Bellek her okumada açılıp kapatılır; HWiNFO yoksa iş burada biter.
//!
//! Gelen veriye güvenilmez: yerler ve sayılar belleğin gerçek boyuna göre denetlenir, olmayacak derece atılır. Ücretsiz
//! sürüm paylaşımı 12 saatte kapatır: bellekte kalan son derece, ölçüm anı eskiyince gösterilmez.
//!
//! Bellek düzeni (boşluksuz, küçük uçlu). Bölümlerin yeri ve öğe boyu başlıkta yazar; yeni sürümler öğenin sonuna alan ekler.

use std::ops::RangeInclusive;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use windows::Win32::Foundation::{CloseHandle, HANDLE, WAIT_ABANDONED, WAIT_OBJECT_0};
use windows::Win32::System::Memory::{
    FILE_MAP_READ, MEMORY_BASIC_INFORMATION, MEMORY_MAPPED_VIEW_ADDRESS, MapViewOfFile, OpenFileMappingW, UnmapViewOfFile, VirtualQuery,
};
use windows::Win32::System::Threading::{OpenMutexW, ReleaseMutex, SYNCHRONIZATION_SYNCHRONIZE, WaitForSingleObject};
use windows::core::{PCWSTR, w};

use super::{Heat, NoTemp};

/// HWiNFO paylaşıyor. Kapatınca yerine "DEAD" yazar.
const ACTIVE: &[u8] = b"HWiS";
/// Başlık: imza, sürüm (4), ölçüm anı (12, Unix saniyesi), sensörlerin yeri, öğe boyu ve sayısı (20, 24, 28), ölçümlerinki (32, 36, 40).
const HEADER: usize = 44;
/// Sensör öğesi: kimlik, sıra, İngilizce adı (8), kullanıcının verdiği ad.
const SENSOR: usize = 264;
const SENSOR_NAME: usize = 8;
/// Ölçüm öğesi: tür, sensörün sırası (4), kimlik, İngilizce adı (12), kullanıcının verdiği ad, birim (268), değer (284).
const READING: usize = 316;
const READING_SENSOR: usize = 4;
const READING_NAME: usize = 12;
const READING_UNIT: usize = 268;
const READING_VALUE: usize = 284;
const NAME: usize = 128;
const UNIT: usize = 16;
/// İkinci sürümün eklediği UTF-8 birim. Ötekisi Windows'un dil ayarına göre yazılır.
const READING_UNIT_UTF8: usize = 444;
/// Sıcaklık türü.
const TEMPERATURE: u32 = 1;

const MEMORY: PCWSTR = w!("Global\\HWiNFO_SENS_SM2");
const MUTEX: PCWSTR = w!("Global\\HWiNFO_SM2_MUTEX");

/// Bundan büyük bellek okunmaz; gerçekte birkaç yüz KB'tır.
const MAX_BYTES: usize = 4 * 1024 * 1024;
/// Ölçüm bundan eskiyse (sn) HWiNFO durmuştur. Kendisi 2 saniyede bir ölçer.
const FRESH: u64 = 20;
/// Kilit bu kadar beklenir (ms).
const WAIT: u32 = 50;
const RANGE: RangeInclusive<f64> = 1.0..=110.0;
const HOT: f64 = 95.0;

/// Windows'tan derece çıkmadı (`why`): HWiNFO açıksa ondan. Daha önce verip artık vermiyorsa nedeni odur.
pub fn read(why: NoTemp) -> Result<Heat, NoTemp> {
    static GAVE: AtomicBool = AtomicBool::new(false);
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |since| since.as_secs());
    let heat = snapshot(MEMORY, MUTEX).and_then(|bytes| cpu_heat(&bytes, now));
    match heat {
        Some(_) => GAVE.store(true, Ordering::Relaxed),
        None if GAVE.load(Ordering::Relaxed) => return Err(NoTemp::Lost),
        None => {}
    }
    heat.ok_or(why)
}

/// Bir bölümün bellekteki yeri.
struct Table {
    at: usize,
    size: usize,
    count: usize,
}

impl Table {
    /// Başlığın `at` konumundaki yer, öğe boyu ve sayı. Öğe beklenenden kısaysa ya da bölüm `len` dışına taşıyorsa yok.
    fn open(bytes: &[u8], at: usize, least: usize, len: usize) -> Option<Self> {
        let field = |i: usize| number(bytes, at + i * 4).map(|n| n as usize);
        let table = Self { at: field(0)?, size: field(1)?, count: field(2)? };
        let fits = table.size.checked_mul(table.count).and_then(|all| all.checked_add(table.at)).is_some_and(|end| end <= len);
        (table.at >= HEADER && table.size >= least && fits).then_some(table)
    }

    fn end(&self) -> usize {
        self.at + self.size * self.count
    }

    fn get<'a>(&self, bytes: &'a [u8], index: usize) -> Option<&'a [u8]> {
        if index >= self.count {
            return None;
        }
        let at = self.at + self.size * index;
        bytes.get(at..at + self.size)
    }
}

/// Sensörler ve ölçümler; imza ya da yerler tutmuyorsa yok. `len`: belleğin tamamının boyu.
fn tables(bytes: &[u8], len: usize) -> Option<(Table, Table)> {
    if bytes.get(..4)? != ACTIVE || number(bytes, 4)? == 0 {
        return None;
    }
    Some((Table::open(bytes, 20, SENSOR, len)?, Table::open(bytes, 32, READING, len)?))
}

/// İşlemcinin derecesi. `now`: şu an (Unix saniyesi).
fn cpu_heat(bytes: &[u8], now: u64) -> Option<Heat> {
    let (sensors, readings) = tables(bytes, bytes.len())?;
    let polled = u64::from_le_bytes(bytes.get(12..20)?.try_into().ok()?);
    if polled.abs_diff(now) > FRESH {
        return None;
    }
    let mut best: Option<(u8, f64)> = None;
    for reading in (0..readings.count).filter_map(|i| readings.get(bytes, i)) {
        if number(reading, 0) != Some(TEMPERATURE) {
            continue;
        }
        let Some(rank) = text(reading, READING_NAME, NAME).and_then(rank) else { continue };
        let sensor = number(reading, READING_SENSOR).and_then(|i| sensors.get(bytes, i as usize));
        if !sensor.and_then(|s| text(s, SENSOR_NAME, NAME)).is_some_and(|name| name.starts_with(b"CPU [#")) {
            continue;
        }
        let Some(degrees) = celsius(reading).filter(|d| RANGE.contains(d)) else { continue };
        // Önce işlemcinin tamamını anlatan ölçüm; aynı sırada olanların en sıcağı.
        if best.is_none_or(|(r, d)| rank < r || (rank == r && degrees > d)) {
            best = Some((rank, degrees));
        }
    }
    let degrees = best?.1.round();
    Some(Heat { degrees: degrees as u8, hot: degrees >= HOT })
}

/// Ölçümün sırası: küçük olan yeğlenir. İşlemcinin derecesi olmayanlar ("Distance to TjMAX": sınıra kalan pay) hiç alınmaz.
fn rank(name: &[u8]) -> Option<u8> {
    Some(match name {
        b"CPU Package" | b"CPU (Tctl/Tdie)" | b"CPU (Tdie)" => 0,
        b"CPU Die (average)" | b"Core Max" => 1,
        // Eski Ryzen'lerde gerçek dereceden 10-27° fazladır: ancak başka ölçüm yoksa.
        b"CPU (Tctl)" => 3,
        _ if name.starts_with(b"CPU CCD") || core(name) => 2,
        _ => return None,
    })
}

/// "Core 0", "P-core 3", "E-core 11": tek çekirdek.
fn core(name: &[u8]) -> bool {
    [&b"Core "[..], b"P-core ", b"E-core "]
        .iter()
        .find_map(|start| name.strip_prefix(*start))
        .is_some_and(|rest| !rest.is_empty() && rest.iter().all(u8::is_ascii_digit))
}

/// Değer, santigrat olarak. HWiNFO'da fahrenhayt seçilmiş olabilir; birimi anlaşılmayan değer alınmaz.
fn celsius(reading: &[u8]) -> Option<f64> {
    let value = f64::from_le_bytes(reading.get(READING_VALUE..READING_VALUE + 8)?.try_into().ok()?);
    let utf8 = || text(reading, READING_UNIT_UTF8, UNIT);
    match text(reading, READING_UNIT, UNIT)?.last() {
        Some(b'C') => Some(value),
        Some(b'F') => Some((value - 32.0) / 1.8),
        _ if utf8().is_some_and(|unit| unit.ends_with(b"C") || unit == "℃".as_bytes()) => Some(value),
        _ if utf8().is_some_and(|unit| unit.ends_with(b"F") || unit == "℉".as_bytes()) => Some((value - 32.0) / 1.8),
        _ => None,
    }
}

fn number(bytes: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?))
}

/// Sıfırla biten metin, sondaki sıfırlar olmadan.
fn text(bytes: &[u8], at: usize, size: usize) -> Option<&[u8]> {
    bytes.get(at..at + size)?.split(|&b| b == 0).next()
}

/// HWiNFO'nun belleğinin kopyası; program kapalıysa ya da paylaşmıyorsa yok.
fn snapshot(memory: PCWSTR, mutex: PCWSTR) -> Option<Vec<u8>> {
    let view = View::open(memory)?;
    // Kilit HWiNFO yazarken okumayı önler. Alınamazsa da okunur: değerler zaten tek tek denetleniyor.
    let _lock = Lock::take(mutex);
    let (sensors, readings) = tables(&view.copy(HEADER)?, view.len)?;
    view.copy(sensors.end().max(readings.end()))
}

struct Mapping(HANDLE);

impl Drop for Mapping {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

struct View {
    at: MEMORY_MAPPED_VIEW_ADDRESS,
    /// Okunabilen bayt.
    len: usize,
    _mapping: Mapping,
}

impl View {
    fn open(name: PCWSTR) -> Option<Self> {
        let mapping = Mapping(unsafe { OpenFileMappingW(FILE_MAP_READ.0, false, name) }.ok()?);
        let at = unsafe { MapViewOfFile(mapping.0, FILE_MAP_READ, 0, 0, 0) };
        if at.Value.is_null() {
            return None;
        }
        let mut view = Self { at, len: 0, _mapping: mapping };
        let mut info = MEMORY_BASIC_INFORMATION::default();
        if unsafe { VirtualQuery(Some(at.Value), &mut info, size_of::<MEMORY_BASIC_INFORMATION>()) } != 0 {
            view.len = info.RegionSize.min(MAX_BYTES);
        }
        Some(view)
    }

    fn copy(&self, len: usize) -> Option<Vec<u8>> {
        if len > self.len {
            return None;
        }
        let mut bytes = vec![0u8; len];
        // `len` bayt bu görünümün içinde; görünüm `self` bırakılana kadar açık.
        unsafe { std::ptr::copy_nonoverlapping(self.at.Value.cast::<u8>(), bytes.as_mut_ptr(), len) };
        Some(bytes)
    }
}

impl Drop for View {
    fn drop(&mut self) {
        unsafe {
            let _ = UnmapViewOfFile(self.at);
        }
    }
}

/// HWiNFO'nun yazarken de aldığı kilit; bırakılınca açılır.
struct Lock(HANDLE);

impl Lock {
    fn take(name: PCWSTR) -> Option<Self> {
        let mutex = unsafe { OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, false, name) }.ok()?;
        let waited = unsafe { WaitForSingleObject(mutex, WAIT) };
        if waited == WAIT_OBJECT_0 || waited == WAIT_ABANDONED {
            return Some(Self(mutex));
        }
        unsafe {
            let _ = CloseHandle(mutex);
        }
        None
    }
}

impl Drop for Lock {
    fn drop(&mut self) {
        unsafe {
            let _ = ReleaseMutex(self.0);
            let _ = CloseHandle(self.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: u64 = 1_798_800_000;
    const INTEL: &str = "CPU [#0]: Intel Core i7-12700K: DTS";
    const BOARD: &str = "Nuvoton NCT6798D";

    fn put(bytes: &mut [u8], at: usize, value: &[u8]) {
        bytes[at..at + value.len()].copy_from_slice(value);
    }

    /// Ölçüm: sensörün sırası, tür, ad, birim, değer.
    type Row<'a> = (u32, u32, &'a str, &'a [u8], f64);

    /// HWiNFO'nun yazdığı gibi bir bellek. `extra`: yeni sürümlerin öğe sonuna eklediği bayt.
    fn memory(sensors: &[&str], rows: &[Row], extra: usize) -> Vec<u8> {
        let (sensor, reading) = (SENSOR + extra, READING + extra);
        let second = HEADER + 4 + sensor * sensors.len();
        let mut bytes = vec![0u8; second + reading * rows.len()];
        put(&mut bytes, 0, ACTIVE);
        put(&mut bytes, 4, &2u32.to_le_bytes());
        put(&mut bytes, 12, &NOW.to_le_bytes());
        for (i, n) in [HEADER + 4, sensor, sensors.len(), second, reading, rows.len()].into_iter().enumerate() {
            put(&mut bytes, 20 + i * 4, &(n as u32).to_le_bytes());
        }
        for (i, name) in sensors.iter().enumerate() {
            put(&mut bytes, HEADER + 4 + sensor * i + SENSOR_NAME, name.as_bytes());
        }
        for (i, (sensor, kind, name, unit, value)) in rows.iter().enumerate() {
            let at = second + reading * i;
            put(&mut bytes, at, &kind.to_le_bytes());
            put(&mut bytes, at + READING_SENSOR, &sensor.to_le_bytes());
            put(&mut bytes, at + READING_NAME, name.as_bytes());
            put(&mut bytes, at + READING_UNIT, unit);
            put(&mut bytes, at + READING_VALUE, &value.to_le_bytes());
        }
        bytes
    }

    fn degrees(sensors: &[&str], rows: &[Row]) -> Option<u8> {
        let plain = cpu_heat(&memory(sensors, rows, 0), NOW);
        assert_eq!(plain, cpu_heat(&memory(sensors, rows, 144), NOW), "uzun öğeler de aynı okunur");
        plain.map(|heat| heat.degrees)
    }

    const C: &[u8] = b"\xB0C";

    #[test]
    fn the_whole_cpu_is_preferred() {
        let rows = [
            (0, 1, "CPU Package", C, 90.0),
            (1, 1, "Core 0", C, 71.0),
            (1, 1, "Core 0 Distance to TjMAX", C, 29.0),
            (1, 3, "CPU Package", C, 99.0),
            (1, 1, "Core Max", C, 72.0),
            (1, 1, "CPU Package", C, 70.4),
        ];
        assert_eq!(degrees(&[BOARD, INTEL], &rows), Some(70));
        assert_eq!(degrees(&[BOARD, INTEL], &rows[..5]), Some(72));
        assert_eq!(degrees(&[BOARD, INTEL], &rows[..4]), Some(71), "yalnız çekirdekler");
        assert_eq!(degrees(&[BOARD, INTEL], &rows[2..4]), None, "sınıra kalan pay ve fan derece değil");
        assert_eq!(degrees(&[BOARD, INTEL], &rows[..1]), None, "anakartın sensörü işlemcininki sayılmaz");

        let amd = ["CPU [#0]: AMD Ryzen 7 5800X: Enhanced"];
        let rows = [(0, 1, "CPU (Tctl)", C, 88.0), (0, 1, "CPU CCD1 (Tdie)", C, 60.0), (0, 1, "CPU (Tctl/Tdie)", C, 64.6)];
        assert_eq!(degrees(&amd, &rows), Some(65));
        assert_eq!(degrees(&amd, &rows[..2]), Some(60));
        assert_eq!(degrees(&amd, &rows[..1]), Some(88));
    }

    #[test]
    fn two_processors_show_the_hotter_one() {
        let rows = [(0, 1, "CPU Package", C, 50.0), (1, 1, "CPU Package", C, 61.0)];
        assert_eq!(degrees(&[INTEL, "CPU [#1]: Intel Xeon"], &rows), Some(61));
    }

    #[test]
    fn units_are_understood() {
        let of = |unit: &[u8], value| degrees(&[INTEL], &[(0, 1, "CPU Package", unit, value)]);
        assert_eq!(of(b"\xB0F", 158.0), Some(70));
        assert_eq!(of("°C".as_bytes(), 70.0), Some(70));
        assert_eq!(of(b"", 70.0), None);
        // Japonca Windows'ta birim tek bir işarettir; UTF-8 olanına bakılır.
        let mut bytes = memory(&[INTEL], &[(0, 1, "CPU Package", b"\x81\x8E", 70.0)], 144);
        let unit = bytes.len() - READING - 144 + READING_UNIT_UTF8;
        assert_eq!(cpu_heat(&bytes, NOW), None);
        put(&mut bytes, unit, "℃".as_bytes());
        assert_eq!(cpu_heat(&bytes, NOW).map(|h| h.degrees), Some(70));
    }

    #[test]
    fn impossible_degrees_are_dropped() {
        for value in [0.0, -5.0, 111.0, 1e300, f64::NAN, f64::INFINITY] {
            assert_eq!(degrees(&[INTEL], &[(0, 1, "CPU Package", C, value)]), None, "{value}");
        }
        let hot = |value| cpu_heat(&memory(&[INTEL], &[(0, 1, "CPU Package", C, value)], 0), NOW).unwrap();
        assert_eq!(hot(94.4), Heat { degrees: 94, hot: false });
        assert_eq!(hot(94.6), Heat { degrees: 95, hot: true });
    }

    #[test]
    fn a_stopped_hwinfo_is_not_shown() {
        let mut bytes = memory(&[INTEL], &[(0, 1, "CPU Package", C, 70.0)], 0);
        assert!(cpu_heat(&bytes, NOW + FRESH).is_some());
        assert!(cpu_heat(&bytes, NOW + FRESH + 1).is_none(), "12 saatlik sınır: son derece bellekte kalır");
        assert!(cpu_heat(&bytes, NOW - 3600).is_none(), "saat geri alındı");
        put(&mut bytes, 0, b"DEAD");
        assert!(cpu_heat(&bytes, NOW).is_none());
    }

    #[test]
    fn broken_memory_is_refused() {
        let good = memory(&[INTEL], &[(0, 1, "CPU Package", C, 70.0)], 0);
        for len in 0..good.len() {
            assert_eq!(cpu_heat(&good[..len], NOW), None, "{len} baytta kesik");
        }
        // Başlıktaki her sayı bozulabilir: çökmez, belleğin dışına bakmaz.
        for at in (20..HEADER).step_by(4) {
            for value in [0, 1, 43, 263, 315, 0x7FFF_FFFF, u32::MAX] {
                let mut bytes = good.clone();
                put(&mut bytes, at, &u32::to_le_bytes(value));
                let heat = cpu_heat(&bytes, NOW);
                assert!(heat.is_none_or(|h| h.degrees == 70), "{at}: {value}");
            }
        }
        let mut lost = good.clone();
        let reading = good.len() - READING;
        put(&mut lost, reading + READING_SENSOR, &9u32.to_le_bytes());
        assert_eq!(cpu_heat(&lost, NOW), None, "olmayan sensör");
        let mut full = good;
        put(&mut full, reading + READING_NAME, &[b'x'; NAME]);
        assert_eq!(cpu_heat(&full, NOW), None, "sonu olmayan ad");
    }

    /// Gerçek bir ortak bellek, başka adla: açma, kilit ve kopyalama HWiNFO olmadan denenir.
    #[test]
    fn shared_memory_is_copied_and_left_open_to_others() {
        use windows::Win32::Foundation::INVALID_HANDLE_VALUE;
        use windows::Win32::System::Memory::{CreateFileMappingW, FILE_MAP_WRITE, PAGE_READWRITE};
        use windows::Win32::System::Threading::CreateMutexW;
        use windows::core::HSTRING;

        let name = |part: &str| HSTRING::from(format!("Local\\zodyvel-sinama-{part}-{}", std::process::id()));
        let (memory_name, mutex_name) = (name("bellek"), name("kilit"));
        let read = || snapshot(PCWSTR(memory_name.as_ptr()), PCWSTR(mutex_name.as_ptr()));
        assert!(read().is_none(), "bellek yok");

        let bytes = memory(&[INTEL], &[(0, 1, "CPU Package", C, 70.0)], 144);
        let mapping = unsafe { CreateFileMappingW(INVALID_HANDLE_VALUE, None, PAGE_READWRITE, 0, 65536, PCWSTR(memory_name.as_ptr())) };
        let _mapping = Mapping(mapping.unwrap());
        assert!(read().is_none(), "bellek boş");
        let at = unsafe { MapViewOfFile(_mapping.0, FILE_MAP_WRITE, 0, 0, 0) };
        unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr(), at.Value.cast::<u8>(), bytes.len()) };
        assert_eq!(read().as_deref(), Some(&bytes[..]), "kilit yokken de okunur");

        let mutex = Mapping(unsafe { CreateMutexW(None, false, PCWSTR(mutex_name.as_ptr())) }.unwrap());
        assert_eq!(read().as_deref(), Some(&bytes[..]));
        // Kilit geri verilmiş olmalı: başka bir iş parçacığı beklemeden alır.
        let free = std::thread::scope(|scope| scope.spawn(|| Lock::take(PCWSTR(mutex_name.as_ptr())).is_some()).join().unwrap());
        assert!(free);

        // Başlık belleğin sonrasını gösteriyor: okunmaz.
        unsafe { at.Value.cast::<u8>().add(40).cast::<u32>().write_unaligned(60_000) };
        assert!(read().is_none());
        unsafe {
            let _ = UnmapViewOfFile(at);
        }
        drop(mutex);
    }

    /// Bu bilgisayarda HWiNFO açıksa okur (yalnız yazdırır: çoğu bilgisayarda yoktur).
    #[test]
    fn real_memory_is_readable() {
        let started = std::time::Instant::now();
        let bytes = snapshot(MEMORY, MUTEX);
        let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs();
        let heat = bytes.as_deref().and_then(|bytes| cpu_heat(bytes, now));
        println!("bellek={:?} derece={heat:?} {} µs", bytes.map(|b| b.len()), started.elapsed().as_micros());
    }
}
