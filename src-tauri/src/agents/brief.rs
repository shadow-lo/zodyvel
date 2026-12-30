//! Oturumun kısa hâli (çember menü): ad, proje ve görünen durum. Adım, cevap, klasör ve onay metni yok.

use super::state::{Snapshot, Status, StepState};
use crate::start::project_of;

/// Hiç olay gelmeyen "çalışıyor" bu kadar sonra bekliyor sayılır (arayüzde mood.ts `QUIET_MS`, `HOLD_QUIET_MS`).
const QUIET_MS: u64 = 5 * 60_000;
const HOLD_QUIET_MS: u64 = 60 * 60_000;

/// Görünen durum.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Tone {
    /// Onay, soru ya da plan kararı bekliyor (adada ya da araçta).
    Approval,
    Working,
    /// Yeni istek bekliyor.
    Answer,
    Done,
    Error,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Brief {
    pub id: String,
    pub name: String,
    pub project: String,
    pub tone: Tone,
    pub last_seen: u64,
}

/// Örnek oturumlar (Ayarlar'daki deneme) girmez.
pub(super) fn briefs(snapshot: &Snapshot, now: u64) -> Vec<Brief> {
    let one = |s: &super::state::Session| Brief {
        id: s.id.clone(),
        name: s.project.clone(),
        project: project_of(&s.category, &s.project).to_owned(),
        tone: tone(s.status, s.missed, s.holding, s.steps.last().is_some_and(|step| step.state == StepState::Now), now.saturating_sub(s.last_seen)),
        last_seen: s.last_seen,
    };
    snapshot.agents.iter().filter(|s| !s.demo).map(one).collect()
}

fn tone(status: Status, missed: bool, holding: bool, busy: bool, quiet: u64) -> Tone {
    match status {
        Status::WaitingApproval => Tone::Approval,
        _ if missed => Tone::Approval,
        Status::Running if !busy && quiet > if holding { HOLD_QUIET_MS } else { QUIET_MS } => Tone::Answer,
        Status::Running => Tone::Working,
        Status::WaitingInput => Tone::Answer,
        Status::Done => Tone::Done,
        Status::Error => Tone::Error,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stuck_running_session_is_not_working() {
        let running = |holding, busy, quiet| tone(Status::Running, false, holding, busy, quiet);
        assert_eq!(running(false, false, QUIET_MS), Tone::Working);
        assert_eq!(running(false, false, QUIET_MS + 1), Tone::Answer);
        assert_eq!(running(false, true, QUIET_MS + 1), Tone::Working);
        assert_eq!(running(true, false, QUIET_MS + 1), Tone::Working);
        assert_eq!(running(true, false, HOLD_QUIET_MS + 1), Tone::Answer);
    }

    #[test]
    fn approval_left_in_the_tool_still_waits() {
        assert_eq!(tone(Status::Running, true, false, true, 0), Tone::Approval);
        assert_eq!(tone(Status::WaitingApproval, false, false, false, u64::MAX), Tone::Approval);
    }
}
