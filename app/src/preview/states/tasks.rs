//! Made-up tasks: their Spaces, cards and conversations.

use crate::*;
use browser::agents::runner::Cli;
use browser::product::PRODUCT;

/// The first task's Space, apart from the ids the rest of the preview takes.
pub(crate) const FIRST_TASK: u64 = 9001;

/// The tasks PREVIEW_TASKS shows: each one's title, status and dot.
pub(crate) const TASKS: [(&str, &str, Dot); 3] = [
    (
        "Find two tickets for Saturday",
        "Step 3 · Clicking “Tickets”",
        Dot::Working,
    ),
    (
        "Compare the museum passes",
        "Stopped after 6 steps",
        Dot::Ended,
    ),
    (
        "Book a table for four",
        "A table for four at 20:00 is held",
        Dot::Done,
    ),
];

/// The done task's answer PREVIEW_REPLY=recipe shows (#4526): a heading, an ingredient list with a
/// nested item, a table with a link, a numbered method and a code block.
const RECIPE: &str = "## Pancakes for four\n\nFrom [Simple pancakes · Recipes](https://recipes.example/pancakes), 4.8 stars from 1,284 reviews.\n\n**Ingredients**\n\n- 200 g plain flour\n- 2 eggs\n  - at room temperature\n- 300 ml milk\n- A pinch of salt\n\n| Pancakes | Flour | Milk | Eggs |\n|---|---|---|---|\n| 8 | 200 g | 300 ml | 2 |\n| 16 | 400 g | 600 ml | 4 |\n\n1. Whisk the flour, eggs and milk into a smooth batter.\n2. Rest it for *30 minutes*.\n3. Fry a ladleful at a time in a hot, buttered pan.\n\n```\nbatter = flour + eggs + milk\n```";

/// What each task was asked, as its view says it.
const ASKED: [&str; 3] = [
    "Find two tickets for Saturday's concert, in the stalls",
    "Compare the museum passes for a weekend in the city",
    "Book a table for four on Friday at 20:00",
];

/// The working task's last three steps, as its trace lines say them.
const WORKING_STEPS: [&str; 3] = [
    "Opened encore.example",
    "Read encore.example",
    "Clicking “Tickets”",
];

/// The working task's four pages, as its conversation lists them: their titles and addresses.
const WORKING_PAGES: [(&str, &str); 4] = [
    ("Seats · Saturday", "https://tickets.example/seats"),
    ("Stalls · Seat map", "https://seatmap.example/stalls"),
    ("Basket · Tickets", "https://tickets.example/basket"),
    ("Directions · Concert hall", "https://maps.example/hall"),
];

/// The pages the stopped task had open.
const STOPPED_PAGES: [(&str, &str); 2] = [
    ("Passes · City Museums", "https://museums.example/passes"),
    ("Weekend pass · Gallery", "https://gallery.example/weekend"),
];

/// The pages the done task left the user, each with its site.
pub(crate) const TASK_PAGES: [(&str, &str); 3] = [
    ("Booking · Taberna", "https://taberna.example/booking"),
    ("Menu · Taberna", "https://taberna.example/menu"),
    ("Directions", "https://maps.example/taberna"),
];

/// A task's pages by its place in `TASKS`, the tabs of its Space, whose icons its card shows:
/// each one's tab, title and address.
pub(crate) fn task_pages(at: usize) -> Vec<(u64, &'static str, &'static str)> {
    let (first, pages): (u64, &[(&str, &str)]) = match at {
        // The bench's task stands on its one page, or has one for each helper (#4102).
        0 if states::var_os("PREVIEW_TASK").is_some() => {
            (200, &HELPER_PAGES[..bench_helpers().unwrap_or(1)])
        }
        0 => (200, &WORKING_PAGES),
        1 => (150, &STOPPED_PAGES),
        _ => (100, &TASK_PAGES),
    };
    let tabs = FIRST_TASK + first..;
    (tabs
        .zip(pages)
        .map(|(tab, &(title, url))| (tab, title, url)))
    .collect()
}

/// The state PREVIEW_TASKS=<state> shows one task's group in, its view over the page area: done,
/// with the pages it left open; needs-you; stopped; interrupted, with its assistant's fix under
/// its header; or two, the done task's group open over the working one's, closed to its header.
/// =open is the working task's, with four pages, the other two closed.
pub(crate) fn group_state() -> Option<String> {
    let state = states::var("PREVIEW_TASKS").ok()?;
    let one = [
        "done",
        "needs-you",
        "stopped",
        "interrupted",
        "not-installed",
        "two",
    ];
    one.contains(&state.as_str()).then_some(state)
}

/// The task whose view PREVIEW_TASKS=<state> opens, by its place in `TASKS`.
pub(crate) fn shown_task(state: &str) -> Option<usize> {
    match state {
        "open" | "needs-you" | "interrupted" => Some(0),
        "stopped" => Some(1),
        "done" | "two" => Some(2),
        _ => None,
    }
}

/// The pages of the helpers PREVIEW_TASK's helper states show (#4102), one each: their titles and
/// addresses. With four, the third is the one its helper handed the user, for the sign-in.
pub(crate) const HELPER_PAGES: [(&str, &str); 4] = [
    ("Seats · Saturday", "https://tickets.example/seats"),
    ("Stalls · Saturday", "https://stalls.example/saturday"),
    ("Sign in · Box Office", "https://boxoffice.example/sign-in"),
    ("Saturday · Encore", "https://encore.example/saturday"),
];

/// What the bench's task says before it starts its four helpers.
const FOUR_SHOPS: &str = "Four shops sell Saturday's stalls. I'll look at all four at once.";

/// What each of the bench's helpers says it's doing, in its own words.
const FINDING: &str = "Finding two seats together in the stalls";

/// What the bench's task named each of its helpers, as an assistant does: its own words.
const HELPER_NAMES: [&str; 4] = [
    "Stalls at Tickets",
    "Stalls at Stalls",
    "Stalls at Box Office",
    "Stalls at Encore",
];

/// Which of `HELPER_PAGES` waits on the user's sign-in.
pub(crate) const HELPER_WAITING: usize = 2;

/// How many helpers the bench's task has, if it shows one with helpers: four, one of them
/// waiting on the user (helpers), stopped at the limit (helpers-limit) or after its turn ended
/// (helpers-ended), or one (helper).
pub(crate) fn bench_helpers() -> Option<usize> {
    match states::var("PREVIEW_TASK").ok()?.as_str() {
        "helpers" | "helpers-limit" | "helpers-ended" => Some(HELPER_PAGES.len()),
        "helper" => Some(1),
        _ => None,
    }
}

/// Whether one of the bench's helpers waits on the user, which its task's header and card say.
pub(crate) fn bench_helper_waits() -> bool {
    states::var("PREVIEW_TASK").as_deref() == Ok("helpers")
}

/// Whether the bench's task handed its one page to the user (PREVIEW_TASK=yours): the page is
/// theirs, so nothing works on it, and the task needs them.
pub(crate) fn bench_yours() -> bool {
    states::var("PREVIEW_TASK").as_deref() == Ok("yours")
}

/// The helpers' lines of the bench's task: each on its page, reading it, and with `waits`, the
/// one that handed its page to the user. None is `running` once the turn is over.
fn helper_lines(count: usize, waits: bool, running: bool) -> Vec<TraceItem> {
    let sites = helper_tabs();
    // Each started 21 s before the bench opens, as on screen 4c, and one that's done ended then.
    let now = std::time::Instant::now();
    let began = now.checked_sub(std::time::Duration::from_secs(21));
    // A helper's step leads with the assistant's own words and has the account at the right,
    // as on sheet 45; the one handed over has only the account.
    let step = |key: usize, tool: &str, title: String, words: &str, under_way| TraceStep {
        kind: Default::default(),
        key,
        glyph: browser::agents::tools::step_glyph(tool),
        title: title.into(),
        description: "".into(),
        running: under_way,
        failed: false,
        opens: Opens::Nothing,
        skill: None,
        under: "".into(),
        page: None,
        says: words.into(),
    };
    // The first one has worked a while (#4464): its done steps stay under its row, those past
    // the newest few folded into one line over them.
    let before = |at: usize, site: &str| -> Vec<TraceStep> {
        let done = [
            ("open_tab", format!("Opened {site}")),
            ("click", "Clicked “Seating plan”".to_string()),
            ("scroll", "Scrolled to “Stalls”".to_string()),
            ("click", "Clicked “Saturday 14 Dec”".to_string()),
        ];
        let done = if at == 0 { &done[..] } else { &done[..1] };
        (done.iter().enumerate())
            .map(|(each, (tool, title))| {
                step(100 * (at + 1) + each, tool, title.clone(), "", false)
            })
            .collect()
    };
    let helper = |at: usize, tool: &str, did: &str, words: &str, under_way| {
        let on = step(
            10 + at,
            tool,
            format!("{did} {}", sites[at].1),
            words,
            under_way,
        );
        let mut steps = before(at, &sites[at].1);
        steps.push(TraceStep {
            key: 100 * (at + 1) + 50,
            ..on.clone()
        });
        TraceItem::Helper {
            step: on,
            name: HELPER_NAMES[at].into(),
            tab: Some(sites[at].0),
            began,
            ended: (!running).then_some(now),
            steps,
        }
    };
    (0..count)
        .map(|at| match (at == HELPER_WAITING && waits, running) {
            (true, _) => helper(at, "hand_off", "Handed you", "", false),
            (false, true) => helper(at, "read_page", "Reading", FINDING, true),
            (false, false) => helper(at, "read_page", "Read", FINDING, false),
        })
        .collect()
}

/// The stretch under way of the bench's task with helpers, whose line its card says too.
fn helper_trace(count: usize, waits: bool) -> Trace {
    Trace {
        key: 10,
        running: true,
        took: None,
        started: None,
        items: helper_lines(count, waits, true),
    }
}

/// The helpers' pages as the task's conversation lists them, each tab with its site: the tiles
/// of Pages, and the icons on the task's card.
pub(crate) fn helper_tabs() -> Vec<(u64, SharedString)> {
    let site = |url: &str| url.split('/').nth(2).unwrap_or("").to_string().into();
    let pages = (FIRST_TASK + 200..).zip(HELPER_PAGES);
    pages.map(|(tab, (_, url))| (tab, site(url))).collect()
}

/// A task's Space, as the core lists one: its agent's name in the agent column, its agent's id
/// a task's (`Fake::space_agent`).
pub(crate) fn task_space(id: u64) -> SpaceEntry {
    (
        id,
        "Task".into(),
        None,
        0,
        "".into(),
        "Claude".into(),
        "".into(),
    )
}

/// The tasks' cards, each asked in `home`.
pub(crate) fn task_cards(home: u64) -> Vec<TaskCard> {
    let card = |(at, (title, status, dot)): (u64, (&str, &str, Dot))| TaskCard {
        agent: format!("task-{at}").into(),
        home,
        space: at,
        name: "Claude".into(),
        replies: true,
        title: title.into(),
        unnamed: false,
        status: status.into(),
        // The working task's last steps. The preview has no pictures, so no card has a plate.
        steps: match dot {
            Dot::Working => WORKING_STEPS.map(SharedString::from).to_vec(),
            _ => Vec::new(),
        },
        last_tab: None,
        // A done task's status is its answer's first line, Latest tasks' one line.
        line: (dot == Dot::Done).then(|| status.into()),
        ended_at: None,
        asks: false,
        dot,
        wait: Default::default(),
        word: Word::for_dot(dot),
        pages: (task_pages((at - FIRST_TASK) as usize).iter())
            .map(|&(tab, ..)| tab)
            .collect(),
        kept_picture: None,
        tier: Default::default(),
        question: None,
        open: match dot {
            Dot::Done => {
                let site = |url: &str| url.split('/').nth(2).unwrap_or("").into();
                let pages = task_pages((at - FIRST_TASK) as usize).into_iter();
                pages.map(|(tab, _, url)| (tab, site(url))).collect()
            }
            _ => Vec::new(),
        },
        page_steps: Vec::new(),
        retry: false,
        fix: None,
        kept: Vec::new(),
    };
    let mut cards: Vec<TaskCard> = (FIRST_TASK..).zip(TASKS).map(card).collect();
    // PREVIEW_SESSION=working, done or open shows an outside agent's card alone: at work after it
    // closed its last page, done with nothing open, and done with its page to open (#3652).
    if let Ok(which) = states::var("PREVIEW_SESSION") {
        let (status, dot, open) = match which.as_str() {
            "working" => ("Step 4 · Closed example.com", Dot::Working, Vec::new()),
            "open" => {
                let page = (FIRST_TASK + 100, "example.com".into());
                ("10:42", Dot::Done, vec![page])
            }
            _ => ("10:42", Dot::Done, Vec::new()),
        };
        return vec![TaskCard {
            agent: "session-1".into(),
            name: "Claude Code".into(),
            replies: false,
            title: "Claude Code".into(),
            status: status.into(),
            dot,
            wait: Default::default(),
            word: Word::for_dot(dot),
            pages: Vec::new(),
            tier: Default::default(),
            open,
            ..card((FIRST_TASK, TASKS[0]))
        }];
    }
    // PREVIEW_TASK_STEP=long gives the working task a step line too long for a narrow window's
    // strip.
    if states::var("PREVIEW_TASK_STEP").as_deref() == Ok("long") {
        cards[0].status =
            "Step 3 · Comparing the seats in rows 12 to 18 for two on the aisle".into();
    }
    // The bench's task with helpers (#4102) says on its card what its conversation does: that it
    // needs the user while one of them waits, else the live line's own words.
    match (bench_helpers(), bench_helper_waits()) {
        (Some(_), true) => {
            let (_, site) = helper_tabs().swap_remove(HELPER_WAITING);
            cards[0].status =
                format!("{} · Sign in to {site}", browser::agents::task::NEEDS_YOU).into();
            cards[0].dot = Dot::Waiting;
            cards[0].word = Word::NeedsYou;
        }
        (Some(count), false) => {
            cards[0].status = helper_trace(count, false).line();
        }
        (None, _) => {}
    }
    if bench_yours() {
        cards[0].status = format!(
            "{} · Sign in to tickets.example",
            browser::agents::task::NEEDS_YOU
        )
        .into();
        cards[0].dot = Dot::Waiting;
    }
    // Each helper's page has its own step, which the strip under it and its tile say.
    if let Some(count) = bench_helpers().filter(|_| bench_ended().is_none()) {
        let steps = helper_lines(count, bench_helper_waits(), true);
        cards[0].page_steps = (helper_tabs().into_iter().zip(steps))
            .filter_map(|((tab, _), step)| match step {
                TraceItem::Helper { step, .. } => Some((tab, step.title)),
                _ => None,
            })
            .collect();
    }
    // The bench's task that has ended (#4105) is done on its card too, which the strip under its
    // page follows, with the page it left the user.
    if let Some(name) = bench_ended() {
        cards[0].name = name.into();
        cards[0].status = "Two seats in row 12 are in your basket".into();
        cards[0].dot = Dot::Done;
        cards[0].open = vec![(FIRST_TASK + 200, "tickets.example".into())];
    }
    // The bench's thread whose run ilo ended over its tools (AP17): interrupted, its card saying
    // why as its line does.
    if states::var("PREVIEW_TASK").is_ok_and(|state| state == "not-our-tools") {
        let name = cards[0].name.clone();
        cards[0].status =
            format!("{PRODUCT} stopped {name}: it started with tools {PRODUCT} doesn't allow.")
                .into();
        cards[0].dot = Dot::Ended;
        cards[0].word = Word::Interrupted;
    }
    // One group's state (`group_state`): the task it's of, alone, or with the one beside it.
    match group_state().as_deref() {
        Some("needs-you") => {
            cards[0].status = format!(
                "{} · Sign in to tickets.example",
                browser::agents::task::NEEDS_YOU
            )
            .into();
            cards[0].dot = Dot::Waiting;
            cards[0].word = Word::NeedsYou;
            cards.truncate(1);
        }
        Some("interrupted") => {
            cards[0].status = "Claude Code isn't signed in.".into();
            cards[0].dot = Dot::Ended;
            cards[0].word = Word::Interrupted;
            cards[0].fix = Some((
                browser::agents::runner::Cli::Claude,
                browser::agents::sign_in::Offer::SignIn,
            ));
            cards.truncate(1);
        }
        // Its assistant's program missing, the card's fix is its row's Install and Sign In (#4100).
        Some("not-installed") => {
            cards[0].status = "Claude isn't installed.".into();
            cards[0].dot = Dot::Ended;
            cards[0].word = Word::Interrupted;
            cards[0].fix = Some((
                browser::agents::runner::Cli::Claude,
                browser::agents::sign_in::Offer::Install,
            ));
            cards.truncate(1);
        }
        Some("stopped") => cards = vec![cards.swap_remove(1)],
        Some("done") => cards = vec![cards.swap_remove(2)],
        Some("two") => drop(cards.remove(1)),
        _ => {}
    }
    // PREVIEW_KNOT=1 titles the first "Hey", to set its knot beside the Google tab's favicon.
    if preview_knot() {
        cards[0].title = "Hey".into();
    }
    // Newest first, as the Agents send them.
    cards.reverse();
    cards
}

/// Whether PREVIEW_KNOT asks for a thread titled "Hey" beside a tab on Google, in the sidebar,
/// the Library and the resting bar's recents.
pub(crate) fn preview_knot() -> bool {
    states::var_os("PREVIEW_KNOT").is_some()
}

/// The assistant of the task PREVIEW_TASK's bench shows as ended (#4105), if it's one of those
/// states: all but picked-up, which a reply set to work again.
pub(crate) fn bench_ended() -> Option<&'static str> {
    match states::var("PREVIEW_TASK").ok()?.as_str() {
        "ended" | "gone" | "not-kept" | "helpers-ended" => Some("Claude"),
        "past" | "past-no-profile" | "past-no-space" => Some("Claude"),
        "codex-ended" => Some("Codex"),
        _ => None,
    }
}

/// The working task's conversation: a step done, one that failed, what the agent said of it, and
/// the step under way, on four pages, so it opens on Pages.
pub(crate) fn task_conversation(agent: SharedString) -> Conversation {
    let (title, _, _) = TASKS[0];
    // Every step is on the tickets page: the first went to it, and its kind, as the glyph says,
    // is what the done stretch's fold counts.
    let step = |key, glyph, title: &str, description: &str, running, failed| TraceStep {
        kind: match glyph {
            "icons/globe.svg" => browser::agents::tools::StepKind::Opened,
            "icons/text-align-start.svg" => browser::agents::tools::StepKind::Read,
            _ => browser::agents::tools::StepKind::Clicked,
        },
        key,
        glyph,
        title: title.into(),
        description: description.into(),
        running,
        failed,
        opens: match failed {
            true => Opens::Text("No element matches “Tickets” on the page".into()),
            false => Opens::Nothing,
        },
        skill: None,
        under: "".into(),
        page: Some(OnPage {
            tab: (key != 0).then_some(FIRST_TASK + 200),
            site: "tickets.example".into(),
            title: match key {
                0 => "".into(),
                _ => WORKING_PAGES[0].0.into(),
            },
            went: key == 0,
        }),
        says: "".into(),
    };
    let (click, read) = ("icons/mouse-pointer-2.svg", "icons/text-align-start.svg");
    let items = vec![
        TraceItem::Step(step(
            0,
            "icons/globe.svg",
            "Opened tickets.example",
            &browser::agents::task::duration(2),
            false,
            false,
        )),
        TraceItem::Step(step(1, read, "Read tickets.example", "", false, false)),
        // As sheet 45 draws a failed step: the assistant's words, its account and why at the right.
        TraceItem::Step(TraceStep {
            says: "Opening Saturday's tickets".into(),
            ..step(2, click, "Couldn't click: not found", "", false, true)
        }),
        TraceItem::Said("The banner is in the way, so I'll close it first.".into()),
        TraceItem::Step(step(3, click, "Clicked “Accept”", "", false, false)),
        TraceItem::Step(step(4, click, "Clicking “Tickets”", "", true, false)),
    ];
    let mut talk = Conversation {
        agent,
        name: "Claude".into(),
        title: title.into(),
        about: format!("{PRODUCT} · Working").into(),
        asked: "Find two tickets for Saturday's concert, in the stalls".into(),
        asked_images: Vec::new(),
        page: None,
        chips: Vec::new(),
        lines: vec![Line::Trace(Trace {
            key: 0,
            running: true,
            took: None,
            started: None,
            items: items.clone(),
        })],
        tabs: vec![
            (FIRST_TASK + 200, "tickets.example".into()),
            (FIRST_TASK + 201, "seatmap.example".into()),
            (FIRST_TASK + 202, "tickets.example".into()),
            (FIRST_TASK + 203, "maps.example".into()),
        ],
        on: Some(FIRST_TASK + 200),
        handed: Vec::new(),
        stoppable: true,
        live: Default::default(),
        open: None,
        answers: Vec::new(),
        writing: false,
        tier: Default::default(),
        finished: Vec::new(),
        folder: None,
        files: Vec::new(),
        adds_files: false,
        images_in: true,
        model: Some(model(Cli::Claude, Some("Opus"))),
        effort: Some((Cli::Claude.efforts().to_vec(), None, None)),
        queued: Vec::new(),
    };
    group_talk(&mut talk, &items);
    bench_task(&mut talk, items);
    // PREVIEW_TASK_QUEUED=1 shows a message waiting for its turn to end, in its row (Q1).
    if states::var("PREVIEW_TASK_QUEUED").is_ok() {
        talk.queued = vec!["And check whether the circle has two together".into()];
    }
    // PREVIEW_TASK_THINKING=run plays its first turn from the send, a stage at a time
    // (`THINKING_GAPS`): Thinking, step one under way, Thinking, step two, Thinking.
    if thinking_runs() {
        let stage = THINKING_STAGE.load(std::sync::atomic::Ordering::Relaxed);
        let mut items = Vec::new();
        if stage >= 1 {
            let (did, took) = match stage {
                1 => ("Opening tickets.example", String::new()),
                _ => ("Opened tickets.example", browser::agents::task::duration(2)),
            };
            let step = step(0, "icons/globe.svg", did, &took, stage == 1, false);
            items.push(TraceItem::Step(step));
        }
        if stage >= 3 {
            let did = if stage == 3 { "Reading" } else { "Read" };
            let did = format!("{did} tickets.example");
            items.push(TraceItem::Step(step(1, read, &did, "", stage == 3, false)));
        }
        if stage % 2 == 0 {
            items.push(TraceItem::Thinking);
        }
        // The request's line until the agent names it, alongside its first step; no page until
        // that step opens one.
        if stage == 0 {
            talk.title = ASKED[0].into();
        }
        talk.tabs.truncate((stage > 0) as usize);
        talk.on = (stage > 0).then_some(FIRST_TASK + 200);
        talk.lines = vec![Line::Trace(Trace {
            key: 0,
            running: true,
            took: None,
            started: Some(*THINKING_SENT.get_or_init(std::time::Instant::now)),
            items,
        })];
    } else if states::var("PREVIEW_TASK_THINKING").is_ok()
        && let Some(Line::Trace(trace)) = talk.lines.last_mut()
    {
        trace.started = std::time::Instant::now().checked_sub(std::time::Duration::from_secs(12));
        for item in &mut trace.items {
            if let TraceItem::Step(step) = item {
                step.running = false;
            }
        }
        trace.items.push(TraceItem::Thinking);
    }
    // PREVIEW_TASK_PAGES=<n> keeps its first n pages: 0 shows it with no rail (#4396).
    if let Some(count) = states::var("PREVIEW_TASK_PAGES")
        .ok()
        .and_then(|n| n.parse().ok())
    {
        talk.tabs.truncate(count);
    }
    talk
}

/// Whether PREVIEW_TASK_THINKING=run plays the working task's first turn from the send (#4527).
pub(crate) fn thinking_runs() -> bool {
    states::var("PREVIEW_TASK_THINKING").as_deref() == Ok("run")
}

/// How long after the window's first frame that turn is sent.
pub(crate) const THINKING_LEAD: u64 = 3000;

/// The wait before each stage of that turn after the first, as a model's between its calls.
pub(crate) const THINKING_GAPS: [u64; 4] = [2400, 1800, 2600, 1600];

/// The stage of that turn the working task's conversation shows.
pub(crate) static THINKING_STAGE: std::sync::atomic::AtomicUsize =
    std::sync::atomic::AtomicUsize::new(0);

/// When the user sent it, which its head counts from at every stage.
static THINKING_SENT: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();

/// A thread's model as its trigger has it: mark, words, own word and whether it opens a menu.
type Model = (
    Option<browser::shell::MakerMark>,
    SharedString,
    SharedString,
    bool,
);

/// A thread's model as its composer's row says it, the app's way (Z54): the model's own name,
/// its default's (as the recorded answers name them) where none is picked, after its provider's
/// mark, opening the model's menu where the CLI takes another.
fn model(cli: Cli, name: Option<&str>) -> Model {
    let caps = cli.caps();
    let word = SharedString::from(name.map_or_else(
        || browser::agents::task::model_name(caps, &crate::recorded_models(caps.id), ""),
        String::from,
    ));
    (Some(caps.mark), word.clone(), word, cli.switches_model())
}

/// The view of a task that isn't at work says what its group's header does: its title, where it
/// is and its pages, after a stretch of work that's over.
fn group_talk(talk: &mut Conversation, items: &[TraceItem]) {
    let cards = task_cards(0);
    let Some(card) = cards.iter().find(|card| card.agent == talk.agent) else {
        return;
    };
    if card.word == Word::Working {
        return;
    }
    let at = (card.space - FIRST_TASK) as usize;
    let site =
        |url: &str| -> SharedString { url.split('/').nth(2).unwrap_or("").to_string().into() };
    let pages = task_pages(at);
    talk.title = card.title.clone();
    talk.asked = ASKED[at].into();
    let name = browser::agents::task::head_name(&card.name, !card.replies);
    talk.about = match card.word {
        Word::Done => format!("{name} · 14:02").into(),
        word => format!("{name} · {}", word.after_name()).into(),
    };
    talk.tabs = (pages.iter().map(|&(tab, _, url)| (tab, site(url)))).collect();
    talk.on = None;
    talk.stoppable = card.word == Word::NeedsYou;
    // The first task's steps are the working conversation's; the others read their first page.
    let read = |key, glyph, did: &str| {
        TraceItem::Step(TraceStep {
            kind: Default::default(),
            key,
            glyph,
            title: format!("{did} {}", site(pages[0].2)).into(),
            description: "".into(),
            running: false,
            failed: false,
            opens: Opens::Nothing,
            skill: None,
            under: "".into(),
            page: Some(OnPage {
                tab: (key != 0).then_some(pages[0].0),
                site: site(pages[0].2),
                title: match key {
                    0 => "".into(),
                    _ => pages[0].1.into(),
                },
                went: key == 0,
            }),
            says: "".into(),
        })
    };
    let steps = match at {
        0 => items[..items.len() - 1].to_vec(),
        _ => vec![
            read(0, "icons/globe.svg", "Opened"),
            read(1, "icons/text-align-start.svg", "Read"),
        ],
    };
    let worked = Line::Trace(Trace {
        key: 0,
        running: false,
        took: Some(40),
        started: None,
        items: steps,
    });
    talk.lines = match card.word {
        Word::Done => {
            talk.finished = vec![(1, "14:02".into())];
            let answer = match states::var("PREVIEW_REPLY").as_deref() {
                Ok("recipe") => RECIPE.into(),
                _ => card.status.clone(),
            };
            vec![worked, Line::Said(answer)]
        }
        Word::NeedsYou => vec![
            worked,
            Line::Ilo(IloLine {
                key: 100,
                kind: IloKind::Yours {
                    tab: pages[0].0,
                    site: None,
                },
                settled: false,
            }),
        ],
        _ => vec![worked],
    };
}

/// PREVIEW_TASK=<state> (#4095's bench) shows the working task's conversation beside its page in
/// one of the states ilo's own lines are made for, from made-up data: working, refused,
/// off-limits, yours, tab-back, signed-in, raised, notes or you-stopped; or of a task that has ended (#4105):
/// ended, picked-up, gone, not-kept or codex-ended; or of one a run of the browser before left,
/// brought back from the Archive: past, past-no-profile or past-no-space; or of one with helpers
/// (#4102): helpers, helper, helpers-limit or helpers-ended; or of one started without what the
/// user gave it (#4101): files-wall.
pub(crate) fn bench_task(talk: &mut Conversation, items: Vec<TraceItem>) {
    let Ok(state) = states::var("PREVIEW_TASK") else {
        return;
    };
    let tab = FIRST_TASK + 200;
    let done = |key, items: &[TraceItem]| {
        Line::Trace(Trace {
            key,
            running: false,
            took: Some(40),
            started: None,
            items: items.to_vec(),
        })
    };
    let working = |key: usize, title: &str| {
        Line::Trace(Trace {
            key,
            running: true,
            took: None,
            started: None,
            items: vec![TraceItem::Step(TraceStep {
                kind: Default::default(),
                key,
                glyph: "icons/mouse-pointer-2.svg",
                title: title.to_string().into(),
                description: "".into(),
                running: true,
                failed: false,
                opens: Opens::Nothing,
                skill: None,
                under: "".into(),
                page: None,
                says: "".into(),
            })],
        })
    };
    let ilo = |key, kind, settled| Line::Ilo(IloLine { key, kind, settled });
    let line = |key, kind| ilo(key, kind, false);
    let before = &items[..items.len() - 1];
    let stopped = |why, at: &str, count| IloKind::Stopped {
        tab,
        at: at.to_string().into(),
        doing: format!("clicking \u{201c}{at}\u{201d}").into(),
        why,
        tier: Tier::Work,
        count,
    };
    // It stands on its one page, beside it.
    talk.tabs.truncate(1);
    talk.lines = match state.as_str() {
        "refused" => vec![
            done(0, before),
            Line::Said(
                "Two seats in row 12 are in the basket. Placing the order is the last step.".into(),
            ),
            line(100, stopped(Why::Order, "Place order", 2)),
        ],
        "off-limits" => vec![
            done(0, before),
            line(100, stopped(Why::Fenced, "seatmap.example", 1)),
        ],
        // The user stopped it: its log ends with how far it got (Z17), and nothing is under way.
        "you-stopped" => {
            talk.about = format!("{} · Stopped", talk.name).into();
            talk.stoppable = false;
            talk.on = None;
            // A thread ilo runs has its line settled from the start: no Hand Back under it.
            vec![
                done(0, before),
                ilo(
                    100,
                    IloKind::YouStopped {
                        pages: 1,
                        client: None,
                    },
                    true,
                ),
            ]
        }
        "yours" => {
            talk.about = format!("{PRODUCT} · {}", browser::agents::task::NEEDS_YOU).into();
            talk.on = None;
            vec![
            done(0, before),
            Line::Said("tickets.example wants you to sign in before it shows the seats. I'll carry on once you hand the tab back.".into()),
            line(100, IloKind::Yours { tab, site: None }),
        ]
        }
        "tab-back" => vec![
            done(0, before),
            Line::Said("I need the seat map back to pick two seats together.".into()),
            line(
                100,
                IloKind::TabBack {
                    tab: FIRST_TASK + 201,
                },
            ),
        ],
        "signed-in" => vec![
            done(0, before),
            line(
                100,
                IloKind::SignedIn {
                    tab,
                    site: "tickets.example".into(),
                    with: SignedInWith::Saved("ada@example.com".into()),
                },
            ),
            working(10, "Reading this page"),
        ],
        "raised" => {
            talk.tier = Tier::Full;
            vec![
                done(0, before),
                ilo(100, stopped(Why::Order, "Place order", 1), true),
                line(
                    101,
                    IloKind::TierChanged {
                        from: Tier::Work,
                        to: Tier::Full,
                    },
                ),
                working(10, "Clicking “Place order”"),
            ]
        }
        // A task started without the folder the user gave it (#4101), each line where it comes:
        // without the folder, a change of level, and what a run before had left running, which
        // ilo ended.
        "files-wall" => {
            let said = |key, kind| ilo(key, kind, true);
            talk.about = format!("{PRODUCT} · Stopped").into();
            talk.stoppable = false;
            talk.on = None;
            vec![
                said(
                    100,
                    IloKind::StartedWithout {
                        folder: "Lisbon trip".into(),
                        why: browser::agents::task::ilo::NotGiven::Gone,
                    },
                ),
                done(0, before),
                Line::Said("Two seats in row 12 are in the basket.".into()),
                Line::you("Put the tickets in the folder too."),
                said(
                    102,
                    IloKind::TierChanged {
                        from: Tier::Work,
                        to: Tier::Full,
                    },
                ),
                said(103, IloKind::EndedLeft),
            ]
        }
        // A task that has ended (#4105): with its reply field, the first one's line saying where
        // the conversation lives, a reply that took it up, and the three lines that stand in the
        // field's place.
        "ended" | "picked-up" | "gone" | "not-kept" | "codex-ended" => {
            let ended = state != "picked-up";
            if state == "codex-ended" {
                talk.name = "Codex".into();
                talk.model = Some(model(Cli::Codex, None));
            }
            talk.about = match ended {
                true => format!("{PRODUCT} · 14:02").into(),
                false => talk.about.clone(),
            };
            talk.stoppable = !ended;
            if ended {
                talk.on = None;
            }
            // Its answer, the line after the trace, finished when the task did.
            talk.finished = vec![(1, "14:02".into())];
            let mut lines = vec![
                done(0, &items),
                Line::Said(
                    "Two seats in row 12 of the stalls are in your basket on tickets.example."
                        .into(),
                ),
            ];
            match state.as_str() {
                "picked-up" => lines.extend([
                    line(100, IloKind::Resumed { tier: Tier::Work }),
                    Line::you("Are there two together for Sunday too?"),
                    working(10, "Reading this page"),
                ]),
                "gone" => lines.push(line(100, IloKind::Gone)),
                "not-kept" => lines.push(line(100, IloKind::NotKept)),
                _ => {}
            }
            lines
        }
        // ilo ended the thread's run before its first answer, as it started with a tool that
        // isn't the browser's (AP17): no step and no answer, only ilo's line.
        "not-our-tools" => {
            talk.about = format!("{PRODUCT} · {}", Word::Interrupted.after_name()).into();
            talk.stoppable = false;
            talk.on = None;
            vec![line(100, IloKind::NotOurTools)]
        }
        // A task a run of the browser before left (#4105), brought back from the Archive: all
        // there is of it is its title and how it ended, so where its messages would begin it says
        // where they are, over its reply field; or, with its profile deleted or left with no
        // Space, that, in the field's place. It ended on an earlier day, so it says the day.
        "past" | "past-no-profile" | "past-no-space" => {
            talk.title = "Concert tickets".into();
            talk.about = format!("{PRODUCT} · 21 Nov").into();
            talk.asked = "".into();
            talk.tabs.clear();
            talk.on = None;
            talk.stoppable = false;
            vec![line(
                100,
                match state.as_str() {
                    "past" => IloKind::KeptHere,
                    "past-no-profile" => IloKind::NoProfile,
                    _ => IloKind::NoSpace,
                },
            )]
        }
        // A task at work with four helpers (#4102), each on a page of its own: the stretch counts
        // them and opens to a line for each, a step's line in ilo's words for the helper's page.
        // The third handed its page to the user for a sign-in, which ilo's line under them says,
        // while the other three go on, so the task needs the user. The conversation opens with
        // the task's first page alone, as the task did; `helper_tabs` are the rest, which the
        // bench gives it once it shows.
        "helpers" => {
            talk.about = format!("{PRODUCT} · {}", browser::agents::task::NEEDS_YOU).into();
            // One of several pages: its line names the page's site (O1).
            let (tab, site) = helper_tabs().remove(HELPER_WAITING);
            let yours = IloKind::Yours {
                tab,
                site: Some(site),
            };
            vec![
                done(0, before),
                Line::Said(FOUR_SHOPS.into()),
                Line::Trace(helper_trace(HELPER_PAGES.len(), true)),
                line(100, yours),
            ]
        }
        // One helper, at work: the live line says "1 helper".
        "helper" => vec![
            done(0, before),
            Line::Said("The stalls are on another page. A helper reads them while I go on.".into()),
            Line::Trace(helper_trace(1, false)),
        ],
        // ilo stopped the task after it started a fifth: its line, with Take Over alone.
        "helpers-limit" => vec![
            done(0, before),
            Line::Said(FOUR_SHOPS.into()),
            Line::Trace(helper_trace(HELPER_PAGES.len(), false)),
            line(
                100,
                IloKind::Helpers {
                    tab,
                    limit: browser::agents::task::ilo::HelpersLimit::Count,
                },
            ),
        ],
        // The turn ended with its helpers: the stretch is over, and no helper's line is under way.
        "helpers-ended" => {
            talk.about = format!("{PRODUCT} · 14:02").into();
            talk.stoppable = false;
            talk.on = None;
            vec![
                done(0, before),
                Line::Said(FOUR_SHOPS.into()),
                Line::Trace(Trace {
                    key: 10,
                    running: false,
                    took: Some(52),
                    started: None,
                    items: helper_lines(HELPER_PAGES.len(), false, false),
                }),
                Line::Said(
                    "Two seats together in row 12 of the stalls are in your basket at \
                     tickets.example, 38 € each. The other three shops have none left."
                        .into(),
                ),
            ]
        }
        // A step whose answer carried a site's skill (#4122), whose row stands before it (#4532).
        "notes" => {
            let github = browser::agents::notes::note_for("https://github.com/").unwrap();
            let opened = TraceStep {
                kind: Default::default(),
                key: 10,
                glyph: "icons/globe.svg",
                title: "Opened GitHub".into(),
                description: browser::agents::task::duration(2).into(),
                running: false,
                failed: false,
                opens: Opens::Nothing,
                skill: Some(github.name),
                under: "".into(),
                page: None,
                says: "".into(),
            };
            let reading = TraceStep {
                kind: Default::default(),
                key: 11,
                glyph: "icons/text-align-start.svg",
                title: "Reading GitHub".into(),
                description: "".into(),
                running: true,
                failed: false,
                opens: Opens::Nothing,
                skill: None,
                under: "".into(),
                page: None,
                says: "Looking for the pull requests that wait on a review".into(),
            };
            let trace = Trace {
                key: 10,
                running: true,
                took: None,
                started: None,
                items: vec![TraceItem::Step(opened), TraceItem::Step(reading)],
            };
            vec![done(0, before), Line::Trace(trace)]
        }
        _ => vec![done(0, before), working(10, "Reading this page")],
    };
}
