//! Dock'un Zody paneline giden oturum satırları. Dock hep ekranda durduğu için panele oturumun kimliği, adı, projesi,
//! klasörü ya da onay metni gitmez: yalnız sıra numarası, durum ve süreler. "Oturuma git" için satırda anlamsız bir
//! anahtar vardır; hangi oturum olduğu yalnız burada, bellekte tutulur (diske ve günlüğe yazılmaz).
use std::sync::Mutex;

use serde::Serialize;

use super::state::Status;

/// Satırın kaynağı; `id` dışarı çıkmaz.
pub struct Seen<'a> {
    pub id: &'a str,
    pub started_at: u64,
    pub status: Status,
    pub status_since: u64,
    pub last_seen: u64,
    pub holding: bool,
    pub busy: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Row {
    /// Oturumun anahtarı: oturum sürdükçe aynı, bitince bir daha kullanılmaz.
    pub key: u32,
    /// "Oturum 1": başlama sırası.
    pub no: u32,
    pub status: Status,
    pub status_since: u64,
    /// Son olay, arka plan işi ve süren adım: arayüz takılı kalan "çalışıyor"u bunlarla düzeltir (mood.ts `liveAgent`).
    pub last_seen: u64,
    pub holding: bool,
    pub busy: bool,
}

/// Anahtar → oturum.
#[derive(Default)]
struct Keys {
    last: u32,
    known: Vec<(u32, String)>,
}

impl Keys {
    fn rows<'a>(&mut self, sessions: impl Iterator<Item = Seen<'a>>) -> Vec<Row> {
        let mut list: Vec<Seen> = sessions.collect();
        list.sort_by(|a, b| a.started_at.cmp(&b.started_at).then(a.id.cmp(b.id)));
        // Biten oturumun anahtarı unutulur.
        self.known.retain(|(_, id)| list.iter().any(|s| s.id == id));
        list.iter()
            .zip(1..)
            .map(|(s, no)| Row {
                key: self.key(s.id),
                no,
                status: s.status,
                status_since: s.status_since,
                last_seen: s.last_seen,
                holding: s.holding,
                busy: s.busy,
            })
            .collect()
    }

    fn key(&mut self, id: &str) -> u32 {
        if let Some((key, _)) = self.known.iter().find(|(_, known)| known == id) {
            return *key;
        }
        self.last += 1;
        self.known.push((self.last, id.to_owned()));
        self.last
    }

    fn session(&self, key: u32) -> Option<String> {
        self.known.iter().find(|(k, _)| *k == key).map(|(_, id)| id.clone())
    }
}

static KEYS: Mutex<Keys> = Mutex::new(Keys { last: 0, known: Vec::new() });

fn keys() -> std::sync::MutexGuard<'static, Keys> {
    KEYS.lock().unwrap_or_else(|p| p.into_inner())
}

pub fn rows<'a>(sessions: impl Iterator<Item = Seen<'a>>) -> Vec<Row> {
    keys().rows(sessions)
}

pub fn session_of(key: u32) -> Option<String> {
    keys().session(key)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seen(id: &str, started_at: u64) -> Seen<'_> {
        Seen { id, started_at, status: Status::Running, status_since: 5, last_seen: 9, holding: false, busy: true }
    }

    #[test]
    fn rows_carry_no_session_identity() {
        let mut keys = Keys::default();
        let rows = keys.rows([seen("arac:gizli-kimlik", 20), seen("codex:baska", 10)].into_iter());
        // Numara başlama sırasıdır.
        assert_eq!(rows.iter().map(|r| r.no).collect::<Vec<_>>(), [1, 2]);
        assert_eq!(keys.session(rows[0].key).as_deref(), Some("codex:baska"));
        let text = serde_json::to_string(&rows).unwrap();
        assert!(!text.contains("gizli") && !text.contains("codex") && !text.contains("arac"));
    }

    #[test]
    fn keys_live_as_long_as_the_session() {
        let mut keys = Keys::default();
        let a = keys.rows([seen("a", 1), seen("b", 2)].into_iter());
        // Aynı oturum aynı anahtar; biten oturumunki geçersiz olur ve yeni oturuma verilmez.
        let b = keys.rows([seen("b", 2), seen("c", 3)].into_iter());
        assert_eq!(b[0].key, a[1].key);
        assert_eq!(keys.session(a[0].key), None);
        assert!(a.iter().all(|r| r.key != b[1].key));
        assert_eq!(keys.session(0), None);
    }
}
