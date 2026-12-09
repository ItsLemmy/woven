use super::*;
use browser::bc_safe::sync_spaces::{
    CoreSpaces, Effects, Millis, Record, SETTLE_MS, SHOWN_SETTLE_MS, Spaces, live::Live,
};

thread_local! {
    static SPACES: RefCell<Spaces> = RefCell::new(Spaces::new());
    static LOOK_WAITING: Cell<bool> = const { Cell::new(false) };
    static SHOWN_WAITING: Cell<bool> = const { Cell::new(false) };
}

fn now_ms() -> Millis {
    (std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH))
        .map_or(0, |since| since.as_millis() as Millis)
}

fn with<T>(change: impl FnOnce(&mut Spaces, &mut CoreSpaces) -> T) -> Option<T> {
    SPACES.with(|spaces| {
        let mut spaces = spaces.try_borrow_mut().ok()?;
        Some(change(&mut spaces, &mut CoreSpaces))
    })
}

fn later(delay: Millis, run: impl FnOnce() + 'static) -> bool {
    let Some(cx) = CX.with_borrow(Clone::clone) else {
        return false;
    };
    let executor = cx.background_executor().clone();
    cx.foreground_executor()
        .spawn(async move {
            if delay > 0 {
                executor.timer(Duration::from_millis(delay as u64)).await;
            }
            run();
        })
        .detach();
    true
}

fn records_of<'a>(records: *const bc::bc_sync_record, count: usize) -> Vec<Record> {
    let records: &'a [bc::bc_sync_record] = match count {
        0 => &[],
        count if !records.is_null() => unsafe { std::slice::from_raw_parts(records, count) },
        _ => &[],
    };
    (records.iter())
        .filter(|record| !record.key.is_null())
        .map(|record| {
            let key = unsafe { CStr::from_ptr(record.key) }
                .to_string_lossy()
                .into_owned();
            let bytes = (!record.bytes.is_null())
                .then(|| unsafe { std::slice::from_raw_parts(record.bytes, record.size) }.to_vec());
            (key, bytes)
        })
        .collect()
}

fn give(records: &[Record]) {
    if records.is_empty() {
        return;
    }
    bc_safe::sync_records_put(
        bc_safe::SYNC_RECORDS_SPACES,
        (records.iter()).map(|(key, bytes)| (key, bytes.as_deref())),
    );
}

fn push_shown() {
    let Some(shown) = with(|spaces, live| {
        let elsewhere = spaces.shown_elsewhere(live);
        if elsewhere.is_empty() {
            return Vec::new();
        }
        let snapshot = Live::read(live);
        let mut shown = Vec::new();
        for space in &snapshot.spaces {
            for row in &space.today {
                let since = (row.node.as_ref()).and_then(|node| elsewhere.get(&node.id));
                if let Some(since) = since {
                    shown.push(bc::bc_sync_shown {
                        tab: row.row,
                        since: *since,
                    });
                }
            }
        }
        shown
    }) else {
        return;
    };
    browser::bc_safe::sync_spaces::shown_elsewhere(&shown);
}

fn follow(effects: Effects) {
    give(&effects.give);
    let paused = SPACES.with(|spaces| spaces.try_borrow().map(|it| it.paused()));
    if let Ok(paused) = paused {
        bc_safe::sync_records_pause(bc_safe::SYNC_RECORDS_SPACES, paused);
    }
    if effects.applied {
        browser::bc_safe::sync_spaces::applied();
    }
    if effects.archive || effects.applied {
        push_shown();
    }
    if effects.look {
        wait_to_look();
    }
    if effects.show {
        wait_to_show();
    }
}

fn wait_to_look() {
    if !later(SETTLE_MS, look) {
        LOOK_WAITING.set(true);
    }
}

fn look() {
    if let Some(effects) = with(|spaces, live| spaces.look(live, now_ms())) {
        follow(effects);
    }
}

fn wait_to_show() {
    if !later(SHOWN_SETTLE_MS, show) {
        SHOWN_WAITING.set(true);
    }
}

fn show() {
    if let Some(effects) = with(|spaces, live| spaces.show(live, now_ms())) {
        follow(effects);
    }
}

pub(crate) fn ready() {
    if LOOK_WAITING.replace(false) {
        with(|spaces, _| spaces.changed());
        wait_to_look();
    }
    if SHOWN_WAITING.replace(false) {
        wait_to_show();
    }
}

pub(crate) fn came(records: *const bc::bc_sync_record, count: usize) {
    let changes = records_of(records, count);
    let Some(effects) = with(|spaces, live| spaces.came(live, &changes, now_ms())) else {
        return;
    };
    follow(effects);
}

pub(crate) unsafe extern "C" fn sync_records_state(
    _: *mut c_void,
    kind: i32,
    state: i32,
    at: f64,
    records: *const bc::bc_sync_record,
    count: usize,
) {
    if kind != bc_safe::SYNC_RECORDS_SPACES {
        return;
    }
    let now = now_ms();
    let effects = match state as u32 {
        bc::BC_SYNC_RECORDS_READY => {
            let stored = (records_of(records, count).into_iter())
                .filter_map(|(key, bytes)| Some((key, bytes?)));
            with(|spaces, _| spaces.ready(stored, true, now))
        }
        bc::BC_SYNC_RECORDS_MERGING => with(|spaces, live| {
            spaces.merging(live);
            Effects::default()
        }),
        bc::BC_SYNC_RECORDS_MERGED => with(|spaces, live| spaces.merged(live)),
        bc::BC_SYNC_RECORDS_OFF => with(|spaces, _| spaces.off()),
        bc::BC_SYNC_RECORDS_DEVICES => with(|spaces, live| {
            let account = Live::account_devices(live);
            let heard = at > 0.0 && spaces.devices_heard((at * 1000.0) as Millis, &account);
            Effects {
                archive: heard || at <= 0.0,
                ..Effects::default()
            }
        }),
        bc::BC_SYNC_RECORDS_LEAVING => with(|spaces, live| {
            let mut effects = spaces.leave(live);
            spaces.left();
            effects.look = false;
            effects.show = false;
            effects
        }),
        _ => None,
    };
    if let Some(effects) = effects {
        follow(effects);
    }
}

pub(crate) unsafe extern "C" fn sync_spaces_changed(_: *mut c_void, shown: bool) {
    let deferred = later(0, move || {
        if shown {
            let wait = with(|spaces, live| spaces.shown_changed(live, now_ms()));
            if wait == Some(true) {
                wait_to_show();
            }
        } else if with(|spaces, _| spaces.changed()) == Some(true) {
            wait_to_look();
        }
    });
    if !deferred && !shown {
        LOOK_WAITING.set(true);
    }
}
