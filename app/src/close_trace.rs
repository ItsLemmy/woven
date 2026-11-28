//! Check-only (#4504): says when a tab closes while a page's dialog is shown for it, and what the app
//! had asked for last, with a monotonic stamp on the dialog's shown, answered and the tab's closed
//! lines. A quit's "Leave site?" went away with its tab, untouched, once, and the log couldn't say
//! what closed the tab. Nothing is kept or logged unless the checks run the app.

use std::{
    collections::HashMap,
    sync::{Mutex, OnceLock},
    time::Instant,
};

#[derive(Default)]
struct Trace {
    /// When each tab's dialog was shown, in ms since the app began, until it's answered.
    shown: HashMap<u64, u128>,
    /// What the app last asked the core to end or close, and when.
    asked: Option<(String, u128)>,
}

static TRACE: Mutex<Option<Trace>> = Mutex::new(None);

fn ms() -> u128 {
    static BEGAN: OnceLock<Instant> = OnceLock::new();
    BEGAN.get_or_init(Instant::now).elapsed().as_millis()
}

fn with(f: impl FnOnce(&mut Trace, u128)) {
    if !(crate::checked() || crate::heard::on()) {
        return;
    }
    if let Ok(mut trace) = TRACE.lock() {
        f(trace.get_or_insert_with(Trace::default), ms());
    }
}

/// The app asks the core to close or quit, for `why`.
pub fn asked(why: &str) {
    with(|trace, now| trace.asked = Some((why.to_string(), now)));
}

/// `tab`'s page's dialog is shown.
pub fn dialog_shown(tab: u64) {
    with(|trace, now| {
        trace.shown.insert(tab, now);
        crate::log!("browser: trace {now} ms: tab {tab} dialog shown");
    });
}

/// `tab`'s page's dialog is answered.
pub fn dialog_answered(tab: u64) {
    with(|trace, now| {
        trace.shown.remove(&tab);
        crate::log!("browser: trace {now} ms: tab {tab} dialog answered");
    });
}

/// `tab` has closed: with its dialog still shown, who asked last.
pub fn tab_closed(tab: u64) {
    with(|trace, now| {
        crate::log!("browser: trace {now} ms: tab {tab} closed");
        if let Some(shown) = trace.shown.remove(&tab) {
            let last = match &trace.asked {
                Some((why, at)) => format!("{why} {} ms before", now - at),
                None => "nothing the app asked".to_string(),
            };
            crate::log!(
                "browser: tab {tab} closed under its dialog, shown {} ms before; last asked: {last}",
                now - shown
            );
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A tab that closes with its dialog shown says so, with what asked last; one whose dialog was
    /// answered first doesn't.
    #[test]
    fn a_tab_closed_under_its_dialog_says_what_asked() {
        crate::heard::listen();
        asked("quit for the user's Quit");
        dialog_shown(901);
        tab_closed(901);
        dialog_shown(902);
        dialog_answered(902);
        tab_closed(902);
        let lines = crate::heard::take();
        let under: Vec<_> = lines
            .iter()
            .filter(|line| line.contains("under its dialog"))
            .collect();
        assert_eq!(under.len(), 1, "{lines:?}");
        assert!(
            under[0].starts_with("browser: tab 901 closed under its dialog"),
            "{under:?}"
        );
        assert!(
            under[0].contains("last asked: quit for the user's Quit"),
            "{under:?}"
        );
        assert!(
            lines.iter().any(|line| line.contains("tab 902 closed")),
            "{lines:?}"
        );
    }
}
