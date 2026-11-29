//! ⌘Q during first run keeps what is set and the next launch resumes at the same step (v9's keys):
//! one number in the profile's folder, the step's place in the design (1 to 7), and nothing else,
//! never a pick or anything typed, as what was set comes back from the settings themselves. It
//! isn't synced, it's in no log line or crash report, and it goes as first run ends. A launch after
//! first run reads only whether it's there.

use gpui::App;

/// The file the step is kept in, in the profile's own folder, as Settings › Appearance keeps the
/// transparency.
const FILE: &str = "first-run-step";

/// The folder it's kept in, where a test says.
struct Kept(String);

impl gpui::Global for Kept {}

/// Set once a launch has read the step kept, so Help › Welcome plays the card from its start.
struct Read;

impl gpui::Global for Read {}

/// Keeps it in `dir` for a test, never the app's own folder, read again as at a launch.
#[cfg(test)]
pub(crate) fn kept_in(dir: String, cx: &mut App) {
    cx.set_global(Kept(dir));
    if cx.has_global::<Read>() {
        cx.remove_global::<Read>();
    }
}

/// The file, in the profile's folder; in a test only where it said, so no test writes into a real
/// home.
fn path(cx: &App) -> Option<std::path::PathBuf> {
    let dir = match cx.try_global::<Kept>() {
        Some(kept) => kept.0.clone(),
        None if cfg!(test) => return None,
        None => crate::profile_dir(),
    };
    Some(std::path::Path::new(&dir).join(FILE))
}

/// First run was left under way in the profile at `dir`, so this launch plays it again.
pub fn waiting(dir: &str) -> bool {
    std::path::Path::new(dir).join(FILE).exists()
}

/// The file that says which first run the profile has had, `new` or `moved`, written as it first
/// shows, and never again. ilo never wrote it, so a profile with Spaces and none is one ilo last
/// opened, which the update brought over (#4510).
const FLOW: &str = "first-run";

/// The first run a launch plays on the profile at `dir`, if any, its Spaces `restored` or not: a
/// new profile's, the move's on a profile ilo last opened, or either left under way by ⌘Q. A new
/// profile is marked as one here, whatever the launch opens, so no later launch takes it for ilo's.
pub fn due(dir: &str, restored: bool) -> Option<super::Flow> {
    use super::Flow;
    let file = std::path::Path::new(dir).join(FLOW);
    let had = std::fs::read_to_string(&file).ok();
    if !restored {
        if had.is_none() {
            _ = std::fs::write(&file, "new");
        }
        return Some(Flow::New);
    }
    match had.as_deref().map(str::trim) {
        None => Some(Flow::Moved),
        Some(had) => waiting(dir).then_some(match had {
            "moved" => Flow::Moved,
            _ => Flow::New,
        }),
    }
}

/// The move's card has shown on the profile, so no later launch plays it but to resume it.
pub(super) fn moved(cx: &App) {
    if let Some(path) = path(cx) {
        _ = std::fs::write(path.with_file_name(FLOW), "moved");
    }
}

/// The step's place kept, if one is and it's a number: at the launch's first card alone.
pub(super) fn read(cx: &mut App) -> Option<u8> {
    if cx.has_global::<Read>() {
        return None;
    }
    cx.set_global(Read);
    std::fs::read_to_string(path(cx)?).ok()?.trim().parse().ok()
}

/// Keeps `place` as the step to resume at.
pub(super) fn keep(place: u8, cx: &App) {
    if let Some(path) = path(cx) {
        _ = std::fs::write(path, place.to_string());
    }
}

/// First run has ended: nothing to resume.
pub(super) fn clear(cx: &App) {
    if let Some(path) = path(cx) {
        _ = std::fs::remove_file(path);
    }
}
