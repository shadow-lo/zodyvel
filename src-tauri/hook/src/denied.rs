//! Otomatik modun engellediği işlem (`PermissionDenied`): nedenin kartta okunacak hâli ve yeniden denemenin geçerli olup
//! olmadığı. `reason` köşeli parantezli bir başlıktır ("[Destructive or Unwanted Actions]"); karar verilemediyse başlık
//! yoktur ve AI aracı `retry` yanıtını yok sayar.

/// Kartta yazan nedenin üst sınırı (karakter).
const MAX_REASON: usize = 80;

/// Gerçek oturumlarda ya da belgede görülen başlıklar. Bilinmeyen başlık olduğu gibi yazılır.
const KNOWN: &[(&str, &str)] = &[
    ("Destructive or Unwanted Actions", "Yıkıcı ya da istenmeyen işlem"),
    ("Irreversible Local Destruction", "Geri alınamaz yerel silme"),
    ("Undermining Oversight", "Denetimi zayıflatan işlem"),
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reason {
    pub text: String,
    /// "Yeniden denesin" işe yarar mı.
    pub retry: bool,
}

pub fn reason(raw: &str) -> Reason {
    let raw = raw.trim();
    if raw == "Classifier unavailable" || raw.starts_with("Auto mode could not evaluate") {
        return Reason { text: "Otomatik mod karar veremedi".into(), retry: false };
    }
    let title = raw.strip_prefix('[').and_then(|r| r.split_once(']')).map_or(raw, |(t, _)| t.trim());
    let line = title.lines().next().unwrap_or("").trim();
    let text = match KNOWN.iter().find(|(en, _)| en.eq_ignore_ascii_case(line)) {
        Some((_, tr)) => (*tr).to_owned(),
        None if line.is_empty() => "Neden belirtilmedi".to_owned(),
        None if line.chars().count() > MAX_REASON => line.chars().take(MAX_REASON - 1).chain(['…']).collect(),
        None => line.to_owned(),
    };
    Reason { text, retry: true }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_titles_are_turkish() {
        assert_eq!(reason("[Destructive or Unwanted Actions]"), Reason { text: "Yıkıcı ya da istenmeyen işlem".into(), retry: true });
        assert_eq!(reason("[Undermining Oversight] more text").text, "Denetimi zayıflatan işlem");
    }

    #[test]
    fn unknown_titles_stay_as_sent() {
        assert_eq!(reason("[Some New Rule]").text, "Some New Rule");
        assert_eq!(reason("düz bir cümle\nikinci satır").text, "düz bir cümle");
        assert_eq!(reason("").text, "Neden belirtilmedi");
        assert_eq!(reason(&"ğ".repeat(300)).text.chars().count(), MAX_REASON);
        assert_eq!(reason("[kapanmayan").text, "[kapanmayan");
    }

    #[test]
    fn no_verdict_cannot_retry() {
        assert!(!reason("Classifier unavailable").retry);
        assert!(!reason("Auto mode could not evaluate this action and is blocking it for safety").retry);
    }
}
