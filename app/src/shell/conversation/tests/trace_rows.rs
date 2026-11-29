//! A trace's rows at the column's width, and its notes as its steps fold (#4528).

use gpui::{FontWeight, Pixels, TestAppContext, VisualTestContext, WindowTextSystem, px, size};

use super::{its_trace, redraw, shown, stepping};
use crate::agents::task::TraceItem;
use crate::shell::Shell;
use crate::tokens::shell::conversation::{TRACE_HANG, TRACE_TEXT};
use crate::tooltip::text_width;
use gpui::Entity;

/// Where `name` was drawn in the last frame, if it was.
fn drawn(
    view: &Entity<super::super::TalkView>,
    name: &str,
    cx: &mut VisualTestContext,
) -> Option<gpui::Bounds<Pixels>> {
    view.read_with(cx, |view, _| view.rows_drawn.borrow().get(name).copied())
}

/// The column's left edge and width, inside the plates the lines' scroll leaves room for.
fn column(view: &Entity<super::super::TalkView>, cx: &mut VisualTestContext) -> (Pixels, Pixels) {
    let lines = drawn(view, "conversation-lines", cx).expect("no lines");
    (
        lines.origin.x + px(TRACE_HANG),
        lines.size.width - px(2. * TRACE_HANG),
    )
}

/// Makes the window as narrow as leaves the column just room for `row`'s line with `words` whole:
/// they start where they do, and what follows them on the line keeps its room. The width the
/// words take.
fn fitted(
    row: &str,
    words: &str,
    shell: &Entity<Shell>,
    view: &Entity<super::super::TalkView>,
    cx: &mut VisualTestContext,
) -> Pixels {
    let width = px(cx.update(|_, cx| {
        let system = WindowTextSystem::new(cx.text_system().clone());
        text_width(
            &words.to_string().into(),
            TRACE_TEXT,
            FontWeight::NORMAL,
            &system,
        )
    }));
    let mut window = px(1400.);
    cx.simulate_resize(size(window, px(900.)));
    redraw(shell, view, cx);
    let (left, mut wide) = column(view, cx);
    let line = drawn(view, row, cx).unwrap_or_else(|| panic!("no {row}"));
    let title = drawn(view, &format!("{row}-words"), cx).expect("no words");
    let after = (line.right() - px(TRACE_HANG)) - title.right();
    let needs = (title.left() - left) + width + after;
    for _ in 0..4 {
        window -= wide - needs;
        cx.simulate_resize(size(window, px(900.)));
        redraw(shell, view, cx);
        wide = column(view, cx).1;
    }
    assert!(
        f32::from(wide - needs).abs() < 0.5,
        "the column is {wide:?}, not {needs:?}"
    );
    width
}

/// A live stretch's rows at a column just as wide as their words keep them whole, with no
/// ellipsis: the fold label over its earlier steps, and the row under way (#4528).
#[gpui::test]
fn a_traces_rows_use_the_columns_whole_width(cx: &mut TestAppContext) {
    let (shell, _, cx) = shown(cx);
    let view = shell.read_with(cx, |shell, _| shell.talk.as_ref().unwrap().view.clone());
    for live in [
        "Sending 2 requests to api.github.com",
        "Clicking “Vegetarian lasagne”",
    ] {
        let mut talk = stepping(7, true);
        if let TraceItem::Step(step) = &mut its_trace(&mut talk).items[6] {
            step.title = live.into();
        }
        shell.update(cx, |shell, cx| shell.set_conversation(Some(talk), cx));
        for (row, words) in [
            ("trace-earlier-0", "2 earlier steps"),
            ("trace-step-6", live),
        ] {
            let width = fitted(row, words, &shell, &view, cx);
            let title = drawn(&view, &format!("{row}-words"), cx).expect("no words");
            assert!(
                title.size.width >= width - px(0.5),
                "“{words}” cut short: {:?} of the {width:?} it takes",
                title.size.width
            );
        }
    }
}

/// A note the agent wrote as it worked goes with the step it leads to: folding a live stretch's
/// earlier steps hides each with its note, a shown step keeps its own, and opening the fold
/// brings both back (#4528).
#[gpui::test]
fn a_folded_step_takes_its_note_with_it(cx: &mut TestAppContext) {
    let (shell, _, cx) = shown(cx);
    let mut talk = stepping(7, true);
    let trace = its_trace(&mut talk);
    // Item 1 leads to step 1, which folds; item 4 to step 3, which shows.
    trace
        .items
        .insert(1, TraceItem::Said("Reading the first page".into()));
    trace
        .items
        .insert(4, TraceItem::Said("Reading the next".into()));
    shell.update(cx, |shell, cx| shell.set_conversation(Some(talk), cx));
    let view = shell.read_with(cx, |shell, _| shell.talk.as_ref().unwrap().view.clone());
    let shown = |cx: &mut VisualTestContext| {
        redraw(&shell, &view, cx);
        (
            drawn(&view, "trace-step-1", cx).is_some(),
            drawn(&view, "trace-said-1", cx).is_some(),
            drawn(&view, "trace-said-4", cx).is_some(),
        )
    };
    assert_eq!(
        shown(cx),
        (false, false, true),
        "folded: step, its note, a shown one's"
    );
    view.update(cx, |view, cx| {
        view.toggle(super::Fold::Earlier(0), false, cx)
    });
    assert_eq!(
        shown(cx),
        (true, true, true),
        "unfolded: step, its note, a shown one's"
    );
    view.update(cx, |view, cx| {
        view.toggle(super::Fold::Earlier(0), false, cx)
    });
    assert_eq!(shown(cx), (false, false, true), "folded again");
}
