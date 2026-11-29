//! A thread's reply as its Markdown lays it out (#4526): headings, lists on lines of their own and
//! nested in, a table's cells in columns, a code block on its plate, raw HTML as words, its links
//! opening tabs of the user's, and a table written in pieces whose settled rows stay put.

use gpui::{Bounds, Entity, Modifiers, Pixels, TestAppContext, VisualTestContext, point, px};

use super::TalkView;
use super::selection_tests::{answer_group, answered, at, clipboard, draw};
use super::tests::conversation;
use crate::agents::task::Line;
use crate::tokens::shell::conversation::{CELL_PAD, CODE_PAD};

/// The recipe a thread answered with, as the lead's run had it (#4526).
const RECIPE: &str = "## Pancakes\n\nFor eight:\n\n- 200 g flour\n- 2 eggs\n  - at room temperature\n- 300 ml milk\n\n| Pancakes | Flour | Milk |\n|---|---|---|\n| 8 | 200 g | 300 ml |\n| 16 | 400 g | 600 ml |\n\n```\nbatter = flour + eggs + milk\n```\n\n<script>alert(1)</script>";

/// Where the reply's `piece` was laid out.
fn bounds(view: &Entity<TalkView>, piece: usize, cx: &mut VisualTestContext) -> Bounds<Pixels> {
    view.read_with(cx, |view, _| {
        let drawn = view.selection.drawn(answer_group(), piece);
        drawn
            .unwrap_or_else(|| panic!("piece {piece} wasn't drawn"))
            .bounds()
    })
}

fn text(view: &Entity<TalkView>, piece: usize, cx: &mut VisualTestContext) -> String {
    view.read_with(cx, |view, _| {
        let drawn = view.selection.drawn_text(answer_group(), piece);
        drawn
            .unwrap_or_else(|| panic!("piece {piece} wasn't drawn"))
            .to_string()
    })
}

/// Each form of the recipe is a text of its own, laid out as it reads: the heading, the
/// paragraph, each item on a line of its own and the nested one further in, the table's cells in
/// columns, the code inside its plate, and the script as its words.
#[gpui::test]
fn a_reply_lays_out_each_form_as_it_reads(cx: &mut TestAppContext) {
    let (_, _, view, cx) = answered(RECIPE, cx);
    let texts: Vec<String> = (0..17).map(|piece| text(&view, piece, cx)).collect();
    assert_eq!(
        texts,
        [
            "Pancakes",
            "For eight:",
            "200 g flour",
            "2 eggs",
            "at room temperature",
            "300 ml milk",
            "Pancakes",
            "Flour",
            "Milk",
            "8",
            "200 g",
            "300 ml",
            "16",
            "400 g",
            "600 ml",
            "batter = flour + eggs + milk",
            "<script>alert(1)</script>",
        ]
    );
    let b: Vec<Bounds<Pixels>> = (0..17).map(|piece| bounds(&view, piece, cx)).collect();
    // Blocks and items go down the column, a line each.
    for (above, below) in [
        (0, 1),
        (1, 2),
        (2, 3),
        (3, 4),
        (4, 5),
        (5, 6),
        (12, 15),
        (15, 16),
    ] {
        assert!(
            b[below].top() >= b[above].bottom(),
            "{} isn't under {}",
            texts[below],
            texts[above]
        );
    }
    // Items are in by their marker's column, the nested one by another.
    assert!(b[2].left() > b[1].left());
    assert_eq!(b[3].left(), b[2].left());
    assert!(b[4].left() > b[3].left());
    assert_eq!(b[5].left(), b[2].left());
    // A table's rows are each one line of cells side by side, each column's cells under each other.
    for row in [6, 9, 12] {
        assert_eq!(b[row].top(), b[row + 1].top(), "row at {row}");
        assert_eq!(b[row].top(), b[row + 2].top(), "row at {row}");
        assert!(b[row].left() < b[row + 1].left() && b[row + 1].left() < b[row + 2].left());
    }
    for column in 6..9 {
        assert_eq!(b[column].left(), b[column + 3].left());
        assert_eq!(b[column].left(), b[column + 6].left());
        assert!(b[column + 3].top() > b[column].top() && b[column + 6].top() > b[column + 3].top());
    }
    assert_eq!(b[6].left(), b[1].left() + px(CELL_PAD[1]));
    // The code is in from the column by its plate's padding.
    assert_eq!(b[15].left(), b[1].left() + px(CODE_PAD[1]));
}

/// A link in a reply's list or table opens its page as a tab of the user's, as a link in their
/// own page would, and asks nothing of the thread's tabs.
#[gpui::test]
fn a_replys_link_opens_a_tab_of_the_users_and_none_of_the_threads(cx: &mut TestAppContext) {
    let reply = "- See [the recipe](https://recipes.example/pancakes)\n\n| Shop | Price |\n|---|---|\n| [Mercado](https://mercado.example/flour) | 2 € |";
    // The list's item, then the table's first body cell.
    for (piece, at_char, url) in [
        (0, "See t".len(), "https://recipes.example/pancakes"),
        (3, 2, "https://mercado.example/flour"),
    ] {
        let (_, host, view, cx) = answered(reply, cx);
        host.take();
        let link = at(&view, answer_group(), piece, at_char, cx);
        cx.simulate_click(link, Modifiers::none());
        assert_eq!(*host.opened_pages.borrow(), [url]);
        let calls = host.take();
        assert!(
            !calls.iter().any(|call| call.starts_with("task")),
            "the thread was asked something: {calls:?}"
        );
    }
}

/// ⌘A and ⌘C over a reply with a table copy its words plain, a table's cells a tab apart and its
/// rows a line, and a drag in one cell selects in that cell, not the one left of it.
#[gpui::test]
fn a_tables_words_copy_as_rows_of_cells(cx: &mut TestAppContext) {
    let reply = "Costs:\n\n| Item | Price |\n|---|---|\n| Flour | 2 € |";
    let (_, _, view, cx) = answered(reply, cx);
    let from = at(&view, answer_group(), 4, 0, cx);
    let to = at(&view, answer_group(), 4, "2".len(), cx);
    super::selection_tests::drag(&view, from, to, cx);
    cx.simulate_keystrokes("cmd-c");
    assert_eq!(clipboard(cx).as_deref(), Some("2"));
    cx.simulate_keystrokes("cmd-a cmd-c");
    assert_eq!(
        clipboard(cx).as_deref(),
        Some("Costs:\nItem\tPrice\nFlour\t2 €")
    );
}

/// The Copy under an answer gives its Markdown as written.
#[gpui::test]
fn the_copy_button_copies_the_replys_markdown(cx: &mut TestAppContext) {
    let (_, _, view, cx) = answered(RECIPE, cx);
    view.update(cx, |view, cx| view.copy_answer(1, cx));
    assert_eq!(clipboard(cx).as_deref(), Some(RECIPE));
}

/// A table the agent writes a piece at a time is a table from its head on, and each row, once it
/// has come, stays where it is as the rest comes, its cells in the columns it settles in.
#[gpui::test]
fn a_table_written_in_pieces_keeps_its_rows_still(cx: &mut TestAppContext) {
    let whole =
        "Costs:\n\n| Item | Price |\n|---|---|\n| Flour | 2 € |\n| Milk | 1 € |\n| Eggs | 3 € |";
    let (shell, _, view, cx) = answered("Costs:", cx);
    let write = |upto: usize, writing: bool, cx: &mut VisualTestContext| {
        let mut talk = conversation(1);
        talk.lines
            .push(Line::Said(whole[..upto].to_string().into()));
        talk.writing = writing;
        shell.update(cx, |shell, cx| shell.set_conversation(Some(talk), cx));
        draw(&view, cx);
    };
    // Each cell's place from the reply's first words, which a scroll moves alike.
    let places = |pieces: std::ops::Range<usize>, cx: &mut VisualTestContext| {
        let first = bounds(&view, 0, cx).origin;
        (pieces)
            .map(|piece| {
                let place = bounds(&view, piece, cx).origin;
                point(place.x - first.x, place.y - first.y)
            })
            .collect::<Vec<_>>()
    };
    let head = whole.find("| Item | Price |").unwrap() + "| Item | Price |".len();
    write(head, true, cx);
    assert_eq!(text(&view, 1, cx), "Item");
    assert_eq!(text(&view, 2, cx), "Price");
    let headed = places(1..3, cx);
    assert_eq!(
        headed[0].y, headed[1].y,
        "the head is a row before its rule comes"
    );
    let mut settled = Vec::new();
    for row in ["| Flour | 2", "| Milk |", "| Eggs | 3 € |"] {
        let end = whole.find(row).unwrap() + row.len();
        for upto in [end - 2, end] {
            write(upto, true, cx);
            let now = places(1..3 + settled.len(), cx);
            assert_eq!(&now[..2], &headed[..], "the head moved at {upto}");
            assert_eq!(&now[2..], &settled[..], "a row moved at {upto}");
        }
        settled = places(3..5 + settled.len(), cx);
    }
    write(whole.len(), false, cx);
    assert_eq!(
        places(3..9, cx),
        settled,
        "the rows moved as the reply finished"
    );
}
