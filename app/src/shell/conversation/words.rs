//! Every word a task's conversation says as ilo: its lines, their buttons, the live line and the
//! composer's row. One table, so a change of wording after the owner has used a build is an edit
//! here (#4086). The tiers' names are the tier table's (agents/tier.rs).

use crate::agents::kept;
use crate::agents::task::ilo::{
    HelpersLimit as Limit, IloButton, IloKind, LeftOut, NotGiven, SignedInWith,
};
use crate::agents::task::{Folded, Live};
use crate::agents::tier::{self, Tier, Why};
use crate::agents::tools::StepKind;
use crate::product::PRODUCT;

/// The product's name, before each of its lines' words.
pub const MARK: &str = PRODUCT;
/// The live line's button, and a Stopped line's first.
pub const TAKE_OVER: &str = "Take Over";
pub const STOP: &str = "Stop";

/// The assistant's own words as a screen reader is told them, the first line of its answer: the
/// mark before them is the app's, and spoken only, so nothing an assistant writes is heard as a
/// line of the product's.
pub fn says(assistant: &str, said: &str) -> String {
    format!("{assistant} says {said}")
}

/// A task the user stopped, as the last line of its log says it.
const YOU_STOPPED: &str = "You stopped it";
/// Before an outside app's name, on its stopped line (TR6).
const RESUME_FROM: &str = "Resume from";

/// The button under an answer that copies it, as a screen reader names it (Z18).
pub const COPY_ANSWER: &str = "Copy Answer";

/// The line over a running stretch's steps, or a working helper's, before the newest it shows
/// (#4464). A draft, owed to the words table.
pub fn earlier(steps: usize) -> String {
    match steps {
        1 => "1 earlier step".to_string(),
        steps => format!("{steps} earlier steps"),
    }
}

/// The line over a stretch's helpers (Z16), for two or more: the table has no line for one.
pub fn split(strands: usize) -> Option<String> {
    (strands > 1).then(|| format!("Split into {strands} strands"))
}

/// The summary over a stretch that's over (TS1, TS1a), from what it counts alone: that it split
/// into `helpers` strands first, then a clause for each of its searches, pages opened and pages
/// read, in the order each first came, at most three, the first in sentence case, joined with
/// commas, no period; with none of those, how many steps it ran, or for thoughts alone how long
/// it `took`. A thought is no step, as the card's count leaves it out. None for a stretch with
/// nothing in it.
pub fn summary(folded: &Folded, helpers: usize, took: u64) -> Option<String> {
    use crate::agents::task::duration;
    let clause = |&(kind, count): &(StepKind, usize)| match (kind, count) {
        (StepKind::Searched, 1) => Some("Searched the web".to_string()),
        (StepKind::Searched, n) => Some(format!("Searched the web {n} times")),
        (StepKind::Opened, 1) => Some("Opened 1 page".to_string()),
        (StepKind::Opened, n) => Some(format!("Opened {n} pages")),
        (StepKind::Read, _) => match folded.read {
            0 => None,
            1 => Some("Read 1 page".to_string()),
            n => Some(format!("Read {n} pages")),
        },
        _ => None,
    };
    let clauses: Vec<String> = (split(helpers).into_iter())
        .chain(folded.kinds.iter().filter_map(clause))
        .take(3)
        .collect();
    let Some((first, rest)) = clauses.split_first() else {
        let thought = |kind: &StepKind| *kind == StepKind::Thought;
        let steps: usize = (folded.kinds.iter())
            .filter(|(kind, _)| !thought(kind))
            .map(|(_, count)| count)
            .sum();
        return match steps {
            0 if folded.kinds.is_empty() => None,
            0 => Some(format!("Thought for {}", duration(took.max(1)))),
            1 => Some("Ran 1 step".to_string()),
            steps => Some(format!("Ran {steps} steps")),
        };
    };
    let rest = rest.iter().map(|clause| {
        let mut chars = clause.chars();
        let lead = chars.next().map(|lead| lead.to_lowercase().to_string());
        lead.unwrap_or_default() + chars.as_str()
    });
    Some(
        std::iter::once(first.clone())
            .chain(rest)
            .collect::<Vec<_>>()
            .join(", "),
    )
}

/// The fold over a stretch of work (Z14), the one place the weaving pair stands: at work, its word
/// and the time so far; done, the time it took.
pub fn fold(took: Option<u64>, so_far: u64) -> (String, String) {
    use crate::agents::task::duration;
    match took {
        Some(took) => (format!("Woven in {}", duration(took)), String::new()),
        None => ("Weaving".to_string(), duration(so_far)),
    }
}

/// The live line's button while the user has the task's page.
pub const HAND_BACK: &str = "Hand Back";

/// The live line's words in a state other than working, one entry each, or None for no line:
/// waiting at a refused or a handed step, ilo's line with its own buttons is the last over the
/// field (the lead, 20:22Z).
pub fn live(live: &Live) -> Option<String> {
    match live {
        Live::Working => None,
        Live::Refused | Live::Handed => None,
        Live::Yours { site: None, .. } | Live::Paused { site: None, .. } => {
            Some(crate::agents::task::DRIVING.into())
        }
        Live::Yours {
            site: Some(site), ..
        }
        | Live::Paused {
            site: Some(site), ..
        } => Some(format!("You're driving {site}")),
        // The question's own line says it, with its answers.
        Live::Asked => None,
    }
}

/// A line's words after the mark: ilo's own, then the name it takes from a page or a site, if it
/// has one, which is drawn apart from them.
pub fn head(kind: &IloKind, agent: &str) -> (String, Option<String>) {
    match kind {
        IloKind::Stopped {
            why: Why::Fenced,
            at,
            ..
        } => (
            format!("stopped {agent} from going to"),
            Some(at.to_string()),
        ),
        // The refused step as it was under way, its control's name keeping its own quotes (B1).
        IloKind::Stopped { doing, .. } if !doing.is_empty() => {
            (format!("stopped {agent} from {doing}"), None)
        }
        // With no step traced to name, never a tool's own name or a raw argument (B1, 15:20Z).
        IloKind::Stopped { .. } => (format!("stopped one of {agent}'s steps"), None),
        // With more than one page, it names the step's (O1).
        IloKind::Yours {
            site: Some(site), ..
        } => ("handed this step on".into(), Some(site.to_string())),
        IloKind::Yours { .. } => ("handed this step to you".into(), None),
        IloKind::TabBack { .. } => (format!("· {agent} needs this tab back"), None),
        // ilo knows the form went, not that the site let the user in (N5, B6 struck).
        IloKind::SignedIn { site, .. } => (
            "filled and sent the sign-in form on".into(),
            Some(site.to_string()),
        ),
        IloKind::TierChanged { to, .. } => {
            (format!("· You set this thread to {}", to.label()), None)
        }
        // AP9 (batch 30): the model's name as its listing gives it, set apart as a name is.
        IloKind::Switched { model } => ("· You switched to".into(), Some(model.to_string())),
        // The pages it held then, by their count alone (Z17).
        IloKind::YouStopped { pages, client } => {
            let mut said = format!("· {YOU_STOPPED}");
            if let Some(pages) = crate::agents::tools::pages_counted(*pages) {
                said = format!("{said} · {pages}");
            }
            if let Some(client) = client {
                said = format!("{said} · {RESUME_FROM} {client}");
            }
            (said, None)
        }
        // The helpers' limit (#4102), by the app's own count, each a whole sentence.
        IloKind::Helpers { limit, .. } => (
            match (*limit, crate::tokens::agents::helpers::MOST) {
                (Limit::Depth, _) => {
                    format!("stopped {agent} when a strand started a strand of its own")
                }
                (Limit::Kind, _) => {
                    format!("stopped {agent} after it started a strand that isn't allowed")
                }
                (Limit::Count, 1) => format!("stopped {agent} after it started more than 1 strand"),
                (Limit::Count, most) => {
                    format!("stopped {agent} after it started more than {most} strands")
                }
            },
            None,
        ),
        // Its run ended before its first answer (AP17), in the helpers' lines' form.
        IloKind::NotOurTools => (
            format!("stopped {agent}: it started with tools {PRODUCT} doesn't allow"),
            None,
        ),
        // What the user gave that the task didn't get (#4101). Each names it, and `tail` ends it.
        IloKind::StartedWithout { folder, .. } => (
            "started this thread without".into(),
            Some(folder.to_string()),
        ),
        IloKind::EndedLeft => (format!("ended what {agent} had left running"), None),
        // The user is the subject, as of a change of level.
        IloKind::Revoked { folder } => ("\u{b7} You revoked".into(), Some(folder.to_string())),
        // G2, its twin.
        IloKind::Added {
            what: LeftOut::Folder(name) | LeftOut::File(name),
        } => ("\u{b7} You added".into(), Some(name.to_string())),
        IloKind::Added {
            what: LeftOut::Files(files),
        } => (format!("\u{b7} You added {files} files"), None),
        // RF2, the twin of G2.
        IloKind::Removed {
            what: LeftOut::Folder(name) | LeftOut::File(name),
        } => ("\u{b7} You removed".into(), Some(name.to_string())),
        IloKind::Removed {
            what: LeftOut::Files(files),
        } => (format!("\u{b7} You removed {files} files"), None),
        // CF1: a copy that failed mid-thread, `tail` ending it after the name.
        IloKind::NotCopiedHere {
            what: LeftOut::Folder(name) | LeftOut::File(name),
        } => ("\u{b7} Couldn\u{2019}t copy".into(), Some(name.to_string())),
        IloKind::NotCopiedHere {
            what: LeftOut::Files(files),
        } => (
            format!("\u{b7} Couldn\u{2019}t copy {files} files to this thread"),
            None,
        ),
        IloKind::FolderGone { folder } => ("revoked".into(), Some(folder.to_string())),
        // X6c: what the copy that failed would have given, by its count.
        IloKind::NotCopied {
            left: LeftOut::File(name) | LeftOut::Folder(name),
        } => ("started this thread without".into(), Some(name.to_string())),
        IloKind::NotCopied {
            left: LeftOut::Files(files),
        } => (
            format!("started this thread without {files} files: {PRODUCT} couldn't copy them"),
            None,
        ),
        IloKind::Resumed { tier } => (format!("resumed this thread at {}", tier.label()), None),
        // Where the assistant is the subject, a middle dot sets ilo's mark off from the sentence.
        // A kept task takes a reply after a quit too, so the words name no end; the reply field
        // says reply, and Settings is where one is removed, so the line says neither.
        IloKind::KeptHere => (format!("· {agent} still has this conversation."), None),
        IloKind::Gone => (format!("· {}", kept::gone_words(agent)), None),
        IloKind::NotKept => (format!("· {agent} didn't keep this conversation."), None),
        IloKind::KeepsNothing => (format!("· {agent} doesn't keep conversations."), None),
        IloKind::NoProfile => ("· This thread's profile was deleted.".into(), None),
        IloKind::NoSpace => ("· This thread's profile has no Space left.".into(), None),
        IloKind::Kept { words } => (words.to_string(), None),
    }
}

/// A line's head as drawn: ilo's words `own`, with `name`, and where `name` stands in it. A
/// page's own words are quoted, so they read as its; a site's name never is, as it's the app's to
/// write.
pub fn with_name(kind: &IloKind, own: &str, name: &str) -> (String, std::ops::Range<usize>) {
    let site = matches!(
        kind,
        IloKind::Stopped {
            why: Why::Fenced,
            ..
        } | IloKind::SignedIn { .. }
            | IloKind::Yours { .. }
    );
    let start = own.len() + 1;
    match (site, kind) {
        (true, IloKind::Yours { .. }) => {
            (format!("{own} {name} to you"), start..start + name.len())
        }
        (true, _) => (format!("{own} {name}"), start..start + name.len()),
        (false, _) => {
            let said = format!("{own} \u{201c}{name}\u{201d}");
            let end = said.len();
            (said, start..end)
        }
    }
}

/// An ilo line as a kept thread's log stores it (agents/kept/log.rs): its words as drawn, the
/// name in them included, and why under them; never its buttons, its link or its count. A file's
/// or a folder's name is left out, as a chip of one is, and so is a saved login's account.
pub fn stored(kind: &IloKind, agent: &str) -> String {
    let (own, name) = head(kind, agent);
    let unnamed = match kind {
        IloKind::NotCopied {
            left: LeftOut::File(_),
        }
        | IloKind::Added {
            what: LeftOut::File(_),
        }
        | IloKind::Removed {
            what: LeftOut::File(_),
        }
        | IloKind::NotCopiedHere {
            what: LeftOut::File(_),
        } => Some("a file"),
        IloKind::StartedWithout { .. }
        | IloKind::NotCopied { .. }
        | IloKind::Revoked { .. }
        | IloKind::Added { .. }
        | IloKind::FolderGone { .. } => Some("a folder"),
        _ => None,
    };
    let mut words = match (name.as_deref(), unnamed) {
        (Some(_), Some(unnamed)) => format!("{own} {unnamed}"),
        (Some(name), None) => with_name(kind, &own, name).0,
        (None, _) => own,
    };
    words.extend(tail(kind));
    let why = match kind {
        IloKind::SignedIn { .. } => None,
        _ => body(kind, name.as_deref().unwrap_or_default()),
    };
    if let Some(why) = why {
        words.push('\n');
        words.push_str(&why);
    }
    words
}

/// What a line says after its name, to its sentence's end, if anything.
pub fn tail(kind: &IloKind) -> Option<String> {
    match kind {
        IloKind::StartedWithout {
            why: NotGiven::Gone,
            ..
        } => Some(format!(": {PRODUCT} couldn't find it")),
        IloKind::StartedWithout {
            why: NotGiven::Never,
            ..
        } => Some(format!(": {PRODUCT} keeps it from threads")),
        IloKind::FolderGone { .. } => Some(format!(": {PRODUCT} couldn't find it")),
        IloKind::NotCopiedHere {
            what: LeftOut::File(_) | LeftOut::Folder(_),
        } => Some(" to this thread".into()),
        IloKind::NotCopied {
            left: LeftOut::File(_) | LeftOut::Folder(_),
        } => Some(format!(": {PRODUCT} couldn't copy it")),
        _ => None,
    }
}

/// Where Settings holds what a line's link points at.
const KEPT_IN: &str = "Settings › Agents";

/// The app's own quiet link under a line, which opens Settings where its words point and changes
/// nothing by itself: under a fence's refusal, the Off limits list.
pub fn link(kind: &IloKind) -> Option<&'static str> {
    match kind {
        IloKind::Stopped {
            why: Why::Fenced, ..
        } => Some(KEPT_IN),
        _ => None,
    }
}

/// What a line says under its head, if anything: why ilo stopped, in the user's terms, or what it
/// signed in with. `at` is the line's name, already cut to its length.
pub fn body(kind: &IloKind, at: &str) -> Option<String> {
    match kind {
        IloKind::Stopped { why, tier, .. } => Some(tier::why_line(*why, *tier, at)),
        IloKind::SignedIn { with, .. } => Some(match with {
            // Labels, so no full stop (N5).
            SignedInWith::Saved(account) => format!("With your saved login, {account}"),
            SignedInWith::Extension(name) => format!("With {name}"),
        }),
        IloKind::Yours { .. }
        | IloKind::TabBack { .. }
        | IloKind::TierChanged { .. }
        | IloKind::Switched { .. } => None,
        IloKind::YouStopped { .. } => None,
        IloKind::Helpers { .. } | IloKind::NotOurTools => None,
        IloKind::StartedWithout { .. }
        | IloKind::EndedLeft
        | IloKind::Revoked { .. }
        | IloKind::Added { .. }
        | IloKind::Removed { .. }
        | IloKind::NotCopiedHere { .. }
        | IloKind::FolderGone { .. }
        | IloKind::NotCopied { .. } => None,
        IloKind::Resumed { .. } => None,
        IloKind::KeptHere
        | IloKind::Gone
        | IloKind::NotKept
        | IloKind::KeepsNothing
        | IloKind::NoProfile
        | IloKind::NoSpace => None,
        IloKind::Kept { .. } => None,
    }
}

/// A repeated refusal's count, at its line's end.
pub fn count(count: u32) -> Option<String> {
    (count > 1).then(|| format!("· {count} times"))
}

/// A button's words.
pub fn button(button: IloButton) -> &'static str {
    match button {
        IloButton::TakeOver => TAKE_OVER,
        IloButton::Raise(Tier::Look) => "Look only",
        IloButton::Raise(Tier::Work) => "Give Work on pages",
        IloButton::Raise(Tier::Full) => "Give Full access",
        IloButton::HandBack | IloButton::PagesBack => "Hand Back",
        IloButton::ShowPage => "Show Page",
        IloButton::NotNow => "Not Now",
        IloButton::StartAgain => "Start Again",
    }
}

/// What a line's buttons promise, under them, if anything.
/// Under Full access, how long it lasts: the behaviours menu's foot, word for word (C3).
pub fn note(buttons: &[IloButton]) -> Option<&'static str> {
    (buttons.contains(&IloButton::Raise(Tier::Full))).then_some("For this thread only")
}

/// The quiet line in the reply field's place, if any: on an outside app's session, which `name`
/// is, where to reply (C2); while Settings › Threads' switch is off, that it is (C1).
pub fn in_reply_place(replies: bool, threads_off: bool, name: &str) -> Option<String> {
    match (replies, threads_off) {
        (false, _) => Some(format!("Reply in {name}.")),
        (true, true) => Some("Threads are off in Settings › Threads.".to_string()),
        (true, false) => None,
    }
}

/// The reply field's placeholder, at work or not (Q2): what typing does then is the queued row's
/// to show. The name of the button that sends what's typed, too, whoever is at work: the user
/// reads ilo as the one at work, never the assistant.
pub const REPLY: &str = "Reply";

/// The queued row's act, which puts its message into the thread's work at once (Q1).
pub const SEND_NOW: &str = "Send Now";
/// The queued row's glyphs, as an assistive app says them (Q1).
pub const EDIT: &str = "Edit";
pub const REMOVE: &str = "Remove";
/// A queued message's clock, its tooltip and its spoken name (WR1).
pub const SENDS_WHEN: &str = "Sends when this step ends";
