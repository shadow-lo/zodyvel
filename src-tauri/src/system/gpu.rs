//! Ekran kartları: ad, kart belleği, güç durumu ve sıcaklık. Yalnız kartları gösteren bir widget görünürken okunur.
//!
//! - Kart belleği: "GPU Adapter Memory" sayacı, Görev Yöneticisi'nin gösterdiği toplam. DXGI `QueryVideoMemoryInfo` yalnız
//!   soran sürecin payını verir; Zodyvel için o hep 0'dı.
//! - Sıcaklık: Windows'un grafik çekirdeği (`D3DKMTQueryAdapterInfo`); NVIDIA, AMD ve Intel için aynı. Sürücü kurulmaz,
//!   yönetici izni gerekmez. Yalnız halkası gösterilen karta sorulur.
//! - Uyuyan kart: sıcaklık sormanın onu uyandırıp uyandırmadığı ölçülemedi. Bu yüzden her seferinde önce Windows'un
//!   kaydındaki güç durumuna bakılır (karta gidilmez); kart tam açık (D0) değilse sorulmaz.

use std::collections::HashMap;
use std::ffi::c_void;

use windows::Wdk::Graphics::Direct3D::{
    D3DKMT_ADAPTER_PERFDATA, D3DKMT_ADAPTER_PERFDATACAPS, D3DKMT_CLOSEADAPTER, D3DKMT_OPENADAPTERFROMLUID,
    D3DKMT_QUERYADAPTERINFO, D3DKMTCloseAdapter, D3DKMTOpenAdapterFromLuid, D3DKMTQueryAdapterInfo, KMTQAITYPE_ADAPTERPERFDATA,
    KMTQAITYPE_ADAPTERPERFDATA_CAPS, KMTQAITYPE_ADAPTERTYPE, KMTQUERYADAPTERINFOTYPE,
};
use windows::Win32::Devices::DeviceAndDriverInstallation::{
    CM_DRP_DEVICE_POWER_DATA, CM_GETIDLIST_FILTER_CLASS, CM_GETIDLIST_FILTER_PRESENT, CM_Get_DevNode_Registry_PropertyW,
    CM_Get_Device_ID_List_SizeW, CM_Get_Device_ID_ListW, CM_LOCATE_DEVNODE_NORMAL, CM_Locate_DevNodeW, CR_SUCCESS,
};
use windows::Win32::Foundation::LUID;
use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory1, DXGI_ADAPTER_DESC1, DXGI_ADAPTER_FLAG_SOFTWARE, IDXGIFactory1};
use windows::Win32::System::Performance::{PDH_FMT_LARGE, PDH_HCOUNTER};
use windows::Win32::System::Power::{CM_POWER_DATA, DEVICE_POWER_STATE, PowerDeviceD0, PowerDeviceUnspecified};
use windows::core::{PCWSTR, w};

use super::{GIB, GpuInfo, Heat, NoTemp, Num, Query, array, luid_of};

/// Bundan az ayrılmış belleği olan kart tümleşiktir: asıl kullandığı, ana bellekten paylaşılan kısımdır.
const OWN_MEMORY: u64 = 512 * 1024 * 1024;
/// `D3DKMT_ADAPTERTYPE` içinde iki kartlı dizüstünün ayrı kartı (`HybridDiscrete`).
const HYBRID_DISCRETE: u32 = 1 << 4;

/// Kartların listesi ve bellek sayacı. Widget görünürken bir kez açılır, görünmez olunca bırakılır.
pub struct Cards {
    list: Vec<Card>,
    memory: Option<Memory>,
    /// Halkası gösterilen kart. Çekmece açılınca bir kez seçilir, kapanana kadar değişmez.
    rail: Option<usize>,
    /// O kartın son derecesi ya da neden olmadığı.
    last: Option<Result<Heat, NoTemp>>,
}

/// Bir okumada sıcaklık için ne yapılacağı.
#[derive(Clone, Copy, PartialEq)]
pub enum Ask {
    /// Dereceyi gösteren yok.
    Nothing,
    /// Karta sorulmaz, son değer yinelenir.
    Last,
    /// Seçilmiş karta sorulur.
    Same,
    /// Kart yeniden seçilir: masaüstü saatlerce açık kalır, bu arada ayrı kart uyuyup uyanabilir.
    Choose,
}

struct Card {
    name: String,
    luid: LUID,
    /// Sayaçlardaki adı: "0x00000000_0x0000d6a3".
    key: String,
    dedicated: u64,
    shared: u64,
    /// Windows'un aygıt kaydındaki düğümleri (güç durumu için). Eşi bulunamazsa boş.
    nodes: Vec<u32>,
}

impl Cards {
    pub fn open() -> Self {
        Self { list: list_cards(), memory: Memory::open(), rail: None, last: None }
    }

    /// Dereceyi gösteren kalmadı: sonraki sefer kart yeniden seçilir.
    pub fn leave_rail(&mut self) {
        (self.rail, self.last) = (None, None);
    }

    /// Kart başına ad, kullanım ve bellek; en çok çalışan başta. `ask`: halkadaki kartın derecesi.
    pub fn read(&mut self, util: &HashMap<String, f64>, ask: Ask) -> Vec<GpuInfo> {
        if ask == Ask::Choose || (ask == Ask::Same && self.rail.is_none()) {
            self.rail = self.choose();
        }
        if matches!(ask, Ask::Same | Ask::Choose) {
            self.last = self.rail.map(|index| self.heat(index));
        }
        let chosen = self.rail.filter(|_| ask != Ask::Nothing);
        let heat = self.last;
        let used = self.memory.as_ref().map(Memory::read).unwrap_or_default();
        let gb = |bytes: u64| (bytes as f64 / GIB * 10.0).round() / 10.0;
        let mut out: Vec<GpuInfo> = self
            .list
            .iter()
            .enumerate()
            .map(|(index, card)| {
                let (used, total) = vram(card.dedicated, card.shared, used.get(&card.key).copied().unwrap_or_default());
                let rail = chosen == Some(index);
                let read = heat.filter(|_| rail);
                let heat = read.and_then(Result::ok);
                GpuInfo {
                    name: card.name.clone(),
                    util: util.get(&card.key).copied().unwrap_or(0.0),
                    vram_used_gb: gb(used),
                    vram_total_gb: gb(total),
                    temp: heat.map(|h| h.degrees),
                    hot: heat.is_some_and(|h| h.hot),
                    no_temp: read.and_then(Result::err),
                    rail,
                }
            })
            .collect();
        out.sort_by(|a, b| b.util.total_cmp(&a.util));
        out
    }

    /// Rayda hangi kart gösterilecek. Türü yalnız uyanık karta sorulur.
    fn choose(&self) -> Option<usize> {
        let seen: Vec<Seen> = self
            .list
            .iter()
            .map(|card| {
                let awake = card.awake();
                let kernel = may_ask(awake, self.list.len()).then(|| Kernel::open(card.luid)).flatten();
                let kind = kernel.and_then(|k| k.ask::<u32>(KMTQAITYPE_ADAPTERTYPE)).unwrap_or(0);
                Seen { awake, discrete: kind & HYBRID_DISCRETE != 0, dedicated: card.dedicated }
            })
            .collect();
        choose_from(&seen)
    }

    /// Kartın şu anki derecesi, yoksa nedeni. Uyuyan karta sorulmaz.
    fn heat(&self, index: usize) -> Result<Heat, NoTemp> {
        let card = self.list.get(index).ok_or(NoTemp::Missing)?;
        let awake = card.awake();
        if !may_ask(awake, self.list.len()) {
            return Err(if awake == Some(false) { NoTemp::Asleep } else { NoTemp::Missing });
        }
        card.heat().ok_or(NoTemp::Missing)
    }
}

impl Card {
    fn awake(&self) -> Option<bool> {
        all_awake(&self.nodes.iter().map(|&node| node_awake(node)).collect::<Vec<_>>())
    }

    /// Karta sorar; kart sıcaklık vermiyorsa None.
    fn heat(&self) -> Option<Heat> {
        let kernel = Kernel::open(self.luid)?;
        let now: D3DKMT_ADAPTER_PERFDATA = kernel.ask(KMTQAITYPE_ADAPTERPERFDATA)?;
        let limits: D3DKMT_ADAPTER_PERFDATACAPS = kernel.ask(KMTQAITYPE_ADAPTERPERFDATA_CAPS).unwrap_or_default();
        heat_from(now.Temperature, limits.TemperatureWarning, limits.TemperatureMax)
    }
}

/// Seçim için bir kart: uyanık mı (None: bilinmiyor), iki kartlı dizüstünün ayrı kartı mı, ayrılmış belleği.
struct Seen {
    awake: Option<bool>,
    discrete: bool,
    dedicated: u64,
}

/// Uyumayan kartlardan ayrı olanı, yoksa belleği çok olanı. Hepsi uyuyorsa aynı sırayla hepsi arasından.
fn choose_from(cards: &[Seen]) -> Option<usize> {
    let best = |all: bool| {
        let open = cards.iter().enumerate().filter(|(_, c)| all || c.awake != Some(false));
        open.max_by_key(|(_, c)| (c.discrete, c.dedicated)).map(|(index, _)| index)
    };
    best(false).or_else(|| best(true))
}

/// Karta soru sorulabilir mi. Durumu okunamayan kart yalnız tek kartsa uyanık sayılır: ekranı o çiziyordur.
fn may_ask(awake: Option<bool>, cards: usize) -> bool {
    awake.unwrap_or(cards == 1)
}

/// Aynı modelden iki kart takılıysa hangisinin hangisi olduğu bilinmez: biri bile uyuyorsa uyuyor sayılır.
fn all_awake(nodes: &[Option<bool>]) -> Option<bool> {
    if nodes.contains(&Some(false)) {
        return Some(false);
    }
    (!nodes.is_empty() && !nodes.contains(&None)).then_some(true)
}

/// 0,1 °C birimindeki değerlerden derece ve ısınma. Kart 0 ya da olmayacak bir değer verdiyse None.
/// Sınır: kartın uyarı sınırı, yoksa en yüksek sınırının 15 altı, o da yoksa 90°.
fn heat_from(now: u32, warning: u32, max: u32) -> Option<Heat> {
    let limit = |v: u32| (600..=1300).contains(&v).then(|| tenths(v));
    let hot_at = limit(warning).or_else(|| limit(max).map(|m| m - 15)).unwrap_or(90);
    (100..=1250).contains(&now).then(|| Heat { degrees: tenths(now), hot: tenths(now) >= hot_at })
}

fn tenths(v: u32) -> u8 {
    ((v + 5) / 10).min(255) as u8
}

/// Kullanılan ve toplam kart belleği. Tümleşik kartta paylaşılan kısım da sayılır.
fn vram(dedicated: u64, shared: u64, (used_dedicated, used_shared): (u64, u64)) -> (u64, u64) {
    let (used, total) = match dedicated >= OWN_MEMORY {
        true => (used_dedicated, dedicated),
        false => (used_dedicated + used_shared, dedicated + shared),
    };
    (used, total.max(used))
}

struct Memory {
    query: Query,
    dedicated: PDH_HCOUNTER,
    shared: PDH_HCOUNTER,
}

impl Memory {
    fn open() -> Option<Self> {
        let query = Query::open()?;
        let dedicated = query.add(w!("\\GPU Adapter Memory(*)\\Dedicated Usage"))?;
        let shared = query.add(w!("\\GPU Adapter Memory(*)\\Shared Usage"))?;
        Some(Self { query, dedicated, shared })
    }

    /// Kart başına kullanılan bellek (ayrılmış, paylaşılan), bayt.
    fn read(&self) -> HashMap<String, (u64, u64)> {
        if !self.query.collect() {
            return HashMap::new();
        }
        by_card(&array(self.dedicated, PDH_FMT_LARGE), &array(self.shared, PDH_FMT_LARGE))
    }
}

/// "luid_0x00000000_0x0000d6a3_phys_0" örnekleri kart başına toplanır.
fn by_card(dedicated: &[(String, Num)], shared: &[(String, Num)]) -> HashMap<String, (u64, u64)> {
    let mut out: HashMap<String, (u64, u64)> = HashMap::new();
    for (list, own) in [(dedicated, true), (shared, false)] {
        for (name, bytes) in list {
            let (Some(key), &Num::I(bytes)) = (luid_of(name), bytes) else { continue };
            let slot = out.entry(key).or_default();
            *(if own { &mut slot.0 } else { &mut slot.1 }) += bytes.max(0) as u64;
        }
    }
    out
}

/// Yazılım (Microsoft Basic Render) kartları dışında DXGI kartları. Hata olursa boş liste: widget yalnız CPU/RAM gösterir.
fn list_cards() -> Vec<Card> {
    let mut out = Vec::new();
    let Ok(factory) = (unsafe { CreateDXGIFactory1::<IDXGIFactory1>() }) else { return out };
    let devices = display_nodes();
    let mut index = 0;
    while let Ok(adapter) = unsafe { factory.EnumAdapters1(index) } {
        index += 1;
        let Ok(desc) = (unsafe { adapter.GetDesc1() }) else { continue };
        if desc.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 != 0 {
            continue;
        }
        let len = desc.Description.iter().position(|&c| c == 0).unwrap_or(desc.Description.len());
        out.push(Card {
            name: String::from_utf16_lossy(&desc.Description[..len]).trim().to_owned(),
            luid: desc.AdapterLuid,
            key: format!("0x{:08x}_0x{:08x}", desc.AdapterLuid.HighPart as u32, desc.AdapterLuid.LowPart),
            dedicated: desc.DedicatedVideoMemory as u64,
            shared: desc.SharedSystemMemory as u64,
            nodes: nodes_of(&device_id(&desc), &devices),
        });
    }
    out
}

/// Kartın Windows aygıt kaydındaki kimliğinin başı.
fn device_id(desc: &DXGI_ADAPTER_DESC1) -> String {
    format!("PCI\\VEN_{:04X}&DEV_{:04X}&SUBSYS_{:08X}&REV_{:02X}\\", desc.VendorId, desc.DeviceId, desc.SubSysId, desc.Revision)
}

fn nodes_of(id: &str, devices: &[(String, u32)]) -> Vec<u32> {
    let same = |full: &str| full.get(..id.len()).is_some_and(|head| head.eq_ignore_ascii_case(id));
    devices.iter().filter(|(full, _)| same(full)).map(|(_, node)| *node).collect()
}

/// Takılı ekran kartlarının kimliği ve düğüm numarası. Yalnız Windows'un aygıt kaydı okunur, karta gidilmez.
fn display_nodes() -> Vec<(String, u32)> {
    // Ekran bağdaştırıcıları sınıfı (GUID_DEVCLASS_DISPLAY).
    const CLASS: PCWSTR = w!("{4d36e968-e325-11ce-bfc1-08002be10318}");
    const FLAGS: u32 = CM_GETIDLIST_FILTER_CLASS | CM_GETIDLIST_FILTER_PRESENT;
    let mut len = 0u32;
    if unsafe { CM_Get_Device_ID_List_SizeW(&mut len, CLASS, FLAGS) } != CR_SUCCESS {
        return Vec::new();
    }
    let mut buf = vec![0u16; len as usize];
    if unsafe { CM_Get_Device_ID_ListW(CLASS, &mut buf, FLAGS) } != CR_SUCCESS {
        return Vec::new();
    }
    buf.split_inclusive(|&c| c == 0)
        .filter(|id| id.len() > 1 && id.ends_with(&[0]))
        .filter_map(|id| {
            let mut node = 0u32;
            let found = unsafe { CM_Locate_DevNodeW(&mut node, PCWSTR(id.as_ptr()), CM_LOCATE_DEVNODE_NORMAL) } == CR_SUCCESS;
            found.then(|| (String::from_utf16_lossy(&id[..id.len() - 1]), node))
        })
        .collect()
}

/// Aygıtın Windows'taki son güç durumu; kayıt okunamazsa None.
fn node_awake(node: u32) -> Option<bool> {
    let mut data = CM_POWER_DATA::default();
    let mut len = size_of::<CM_POWER_DATA>() as u32;
    let status = unsafe {
        CM_Get_DevNode_Registry_PropertyW(node, CM_DRP_DEVICE_POWER_DATA, None, Some((&raw mut data).cast::<c_void>()), &mut len, 0)
    };
    if status != CR_SUCCESS { None } else { is_on(data.PD_MostRecentPowerState) }
}

/// Yalnız D0 açık sayılır (D3 uyku, D1 ve D2 ara durumlar).
fn is_on(state: DEVICE_POWER_STATE) -> Option<bool> {
    (state != PowerDeviceUnspecified).then_some(state == PowerDeviceD0)
}

/// Grafik çekirdeğinde açılmış kart; bırakılınca kapanır.
struct Kernel(u32);

impl Kernel {
    fn open(luid: LUID) -> Option<Self> {
        let mut open = D3DKMT_OPENADAPTERFROMLUID { AdapterLuid: luid, hAdapter: 0 };
        unsafe { D3DKMTOpenAdapterFromLuid(&mut open) }.is_ok().then_some(Self(open.hAdapter))
    }

    /// `T` sorulan türün tam yapısı olmalı: Windows boyutu birebir ister, fazlasını da geri çevirir.
    fn ask<T: Default>(&self, kind: KMTQUERYADAPTERINFOTYPE) -> Option<T> {
        let mut data = T::default();
        let mut query = D3DKMT_QUERYADAPTERINFO {
            hAdapter: self.0,
            Type: kind,
            pPrivateDriverData: (&raw mut data).cast::<c_void>(),
            PrivateDriverDataSize: size_of::<T>() as u32,
        };
        unsafe { D3DKMTQueryAdapterInfo(&mut query) }.is_ok().then_some(data)
    }
}

impl Drop for Kernel {
    fn drop(&mut self) {
        unsafe {
            let _ = D3DKMTCloseAdapter(&D3DKMT_CLOSEADAPTER { hAdapter: self.0 });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::System::Power::PowerDeviceD3;

    const MB: u64 = 1024 * 1024;

    #[test]
    fn rail_shows_the_discrete_card_unless_it_sleeps() {
        let integrated = |awake| Seen { awake, discrete: false, dedicated: 485 * MB };
        // Uyuyan karta türü sorulmaz: ayrı olduğu belleğinden anlaşılır.
        let own = |awake| Seen { awake, discrete: awake == Some(true), dedicated: 3962 * MB };
        assert_eq!(choose_from(&[integrated(Some(true)), own(Some(true))]), Some(1));
        assert_eq!(choose_from(&[integrated(Some(true)), own(Some(false))]), Some(0), "ayrı kart uyuyor");
        assert_eq!(choose_from(&[integrated(Some(false)), own(Some(false))]), Some(1), "ikisi de uyuyor");
        assert_eq!(choose_from(&[integrated(Some(true)), own(None)]), Some(1), "durumu bilinmiyor");
        assert_eq!(choose_from(&[integrated(None)]), Some(0));
        assert_eq!(choose_from(&[]), None);
        // Tümleşik karta ana bellekten çok yer ayrılmış olsa da ayrı kart seçilir.
        let large = Seen { awake: Some(true), discrete: false, dedicated: 8192 * MB };
        assert_eq!(choose_from(&[large, own(Some(true))]), Some(1));
    }

    #[test]
    fn sleeping_card_is_never_asked() {
        assert!(may_ask(Some(true), 2) && !may_ask(Some(false), 2) && !may_ask(Some(false), 1));
        assert!(may_ask(None, 1), "tek kart ekranı çiziyor");
        assert!(!may_ask(None, 2), "uyuyor olabilir");

        assert_eq!(is_on(PowerDeviceD0), Some(true));
        assert_eq!(is_on(PowerDeviceD3), Some(false));
        assert_eq!(is_on(PowerDeviceUnspecified), None);

        assert_eq!(all_awake(&[Some(true)]), Some(true));
        assert_eq!(all_awake(&[Some(true), Some(false)]), Some(false), "aynı modelden biri uyuyor");
        assert_eq!(all_awake(&[None, Some(false)]), Some(false));
        assert_eq!(all_awake(&[None, Some(true)]), None);
        assert_eq!(all_awake(&[]), None, "aygıt kaydında eşi yok");
    }

    #[test]
    fn heat_uses_the_cards_own_limit() {
        let heat = |degrees, hot| Some(Heat { degrees, hot });
        assert_eq!(heat_from(724, 870, 1050), heat(72, false));
        assert_eq!(heat_from(869, 870, 1050), heat(87, true), "87° yazıyorsa 87° sınırına ulaşmıştır");
        assert_eq!(heat_from(894, 0, 1050), heat(89, false), "uyarı sınırı yok: en yüksek sınırın 15 altı");
        assert_eq!(heat_from(900, 0, 1050), heat(90, true));
        assert_eq!(heat_from(890, 0, 0), heat(89, false), "hiç sınır yok: 90°");
        assert_eq!(heat_from(900, 0, 0), heat(90, true));
        assert_eq!(heat_from(850, 100, 9000), heat(85, false), "olmayacak sınırlar sayılmaz");
        assert_eq!(heat_from(0, 870, 1050), None, "kart sıcaklık vermiyor");
        assert_eq!(heat_from(2550, 870, 1050), None);
        assert_eq!(heat_from(u32::MAX, u32::MAX, u32::MAX), None);
    }

    #[test]
    fn memory_is_counted_like_task_manager() {
        assert_eq!(vram(3962 * MB, 7778 * MB, (724 * MB, 903 * MB)), (724 * MB, 3962 * MB), "ayrı kart");
        assert_eq!(vram(485 * MB, 7778 * MB, (376 * MB, 315 * MB)), (691 * MB, 8263 * MB), "tümleşik kart ana belleği de kullanır");
        assert_eq!(vram(1024 * MB, 0, (1100 * MB, 0)), (1100 * MB, 1100 * MB));
    }

    #[test]
    fn memory_counters_are_split_by_card() {
        let sample = |name: &str, bytes| (name.to_owned(), Num::I(bytes));
        let used = by_card(
            &[sample("luid_0x00000000_0x0000D6A3_phys_0", 3), sample("luid_0x00000000_0x0000d6a3_phys_1", 4), sample("_Total", 99)],
            &[sample("luid_0x00000000_0x0000D6A3_phys_0", 10), sample("luid_0x00000000_0x0000aaaa_phys_0", -1)],
        );
        assert_eq!(used, HashMap::from([("0x00000000_0x0000d6a3".to_owned(), (7, 10)), ("0x00000000_0x0000aaaa".to_owned(), (0, 0))]));
    }

    #[test]
    fn card_is_matched_with_its_windows_device() {
        let desc = DXGI_ADAPTER_DESC1 { VendorId: 0x10DE, DeviceId: 0x25A0, SubSysId: 0x0A83_1028, Revision: 0xA1, ..Default::default() };
        let id = device_id(&desc);
        assert_eq!(id, r"PCI\VEN_10DE&DEV_25A0&SUBSYS_0A831028&REV_A1\");
        let devices = [
            (r"PCI\VEN_1002&DEV_1681&SUBSYS_0A831028&REV_C8\4&1".to_owned(), 1),
            (r"PCI\VEN_10DE&DEV_25A0&SUBSYS_0A831028&REV_A1\4&2".to_owned(), 2),
            (r"pci\ven_10de&dev_25a0&subsys_0a831028&rev_a1\4&3".to_owned(), 3),
            (r"ROOT\DISPLAY\0000".to_owned(), 4),
        ];
        assert_eq!(nodes_of(&id, &devices), [2, 3]);
    }

    /// Bu bilgisayarın gerçek kartlarını okur (Windows'a özgü proje).
    #[test]
    fn real_cards_are_readable() {
        let mut cards = Cards::open();
        for card in &cards.list {
            let (own, shared) = (card.dedicated / MB, card.shared / MB);
            println!("{} uyanık={:?} aygıt={} ayrılmış={own} MB paylaşılan={shared} MB", card.name, card.awake(), card.nodes.len());
        }
        let list = cards.read(&HashMap::new(), Ask::Same);
        println!("{list:?}");
        assert!(list.iter().all(|g| !g.name.is_empty() && g.vram_used_gb <= g.vram_total_gb));
        assert!(list.iter().all(|g| g.rail || (g.temp.is_none() && !g.hot)), "yalnız raydaki karta sorulur");
        assert!(list.iter().all(|g| (g.rail && g.temp.is_none()) == g.no_temp.is_some()), "derece yoksa nedeni var");
        let temps = |list: &[GpuInfo]| list.iter().map(|g| (g.name.clone(), g.rail, g.temp, g.no_temp)).collect::<Vec<_>>();
        assert_eq!(temps(&cards.read(&HashMap::new(), Ask::Last)), temps(&list), "sorulmayınca son değer durur");
        assert_eq!(cards.read(&HashMap::new(), Ask::Choose).iter().filter(|g| g.rail).count(), list.iter().filter(|g| g.rail).count());
        let plain = cards.read(&HashMap::new(), Ask::Nothing);
        assert!(plain.iter().all(|g| !g.rail && g.temp.is_none() && g.no_temp.is_none()), "bilgisayar görünümü kapalı");
    }
}
