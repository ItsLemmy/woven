use gpui::{
    Bounds, Entity, Modifiers, MouseButton, MouseDownEvent, Pixels, Point, TestAppContext,
    VisualTestContext, point, px,
};

use super::{conversation, redraw, shown, stage_drawn};
use crate::shell::recorder::Recorder;
use crate::shell::{Shell, TilesWidth};
use crate::tokens::shell::conversation::{COLUMN_LEAST, INSET};
use crate::tokens::shell::task::{RAIL_BREAKPOINT, RAIL_EDGE, RAIL_WIDTH, TILE_PICTURE};

type View = Entity<super::super::TalkView>;

const WIDE: f32 = 1572.;

fn staged(
    cx: &mut TestAppContext,
) -> (
    Entity<Shell>,
    std::rc::Rc<Recorder>,
    View,
    &mut VisualTestContext,
) {
    let (shell, host, cx) = shown(cx);
    let view = talk(&shell, cx);
    (shell, host, view, cx)
}

fn talk(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> View {
    let mut talk = conversation(1);
    talk.tabs = vec![(30, "tickets.example".into()), (31, "seats.example".into())];
    shell.update(cx, |shell, cx| shell.set_conversation(Some(talk), cx));
    shell.read_with(cx, |shell, _| shell.talk.as_ref().unwrap().view.clone())
}

fn divider(view: &View, cx: &mut VisualTestContext) -> Option<Bounds<Pixels>> {
    view.read_with(cx, |view, _| {
        view.rows_drawn
            .borrow()
            .get("conversation-divider")
            .copied()
    })
}

fn tiles(view: &View, cx: &mut VisualTestContext) -> Vec<Bounds<Pixels>> {
    view.read_with(cx, |view, _| {
        view.drawn.borrow().iter().map(|(_, at)| *at).collect()
    })
}

fn drag(by: f32, shell: &Entity<Shell>, view: &View, cx: &mut VisualTestContext) -> Point<Pixels> {
    let from = divider(view, cx).expect("no divider").center();
    let to = point(from.x + px(by), from.y);
    cx.simulate_mouse_down(from, MouseButton::Left, Modifiers::none());
    redraw(shell, view, cx);
    for part in 1..=4 {
        let at = point(from.x + px(by * part as f32 / 4.), from.y);
        cx.simulate_mouse_move(at, MouseButton::Left, Modifiers::none());
        redraw(shell, view, cx);
    }
    to
}

fn release(at: Point<Pixels>, shell: &Entity<Shell>, view: &View, cx: &mut VisualTestContext) {
    cx.simulate_mouse_up(at, MouseButton::Left, Modifiers::none());
    redraw(shell, view, cx);
}

fn width(view: &View, cx: &mut VisualTestContext) -> f32 {
    let tiles = tiles(view, cx);
    let first = tiles.first().expect("no tiles");
    assert!(
        tiles.iter().all(|tile| tile.size == first.size),
        "{tiles:?}"
    );
    let width = f32::from(first.size.width);
    let high = f32::from(first.size.height);
    assert!(
        (high - TILE_PICTURE * width / RAIL_WIDTH).abs() < 0.5,
        "a {width} tile is {high} high"
    );
    width
}

fn widest(wide: f32) -> f32 {
    wide - COLUMN_LEAST - 2. * INSET - RAIL_EDGE
}

#[gpui::test]
fn dragging_the_divider_left_widens_the_tiles_between_today_and_a_readable_column(
    cx: &mut TestAppContext,
) {
    let (shell, host, view, cx) = staged(cx);
    stage_drawn(WIDE, &shell, &view, cx);
    assert_eq!(width(&view, cx), RAIL_WIDTH);
    let line = divider(&view, cx).expect("no divider beside the tiles");
    let tile = tiles(&view, cx)[0];
    assert!(line.right() <= tile.left(), "{line:?} over {tile:?}");
    let column = view
        .read_with(cx, |view, _| view.composer_drawn.get())
        .unwrap();
    assert!(line.left() >= column.right(), "{line:?} over {column:?}");
    host.take();

    let at = drag(-200., &shell, &view, cx);
    assert_eq!(width(&view, cx), RAIL_WIDTH + 200., "while dragging");
    let column = view
        .read_with(cx, |view, _| view.composer_drawn.get())
        .unwrap();
    assert!(
        column.right() <= tiles(&view, cx)[0].left(),
        "the column didn't reflow: {column:?}"
    );
    assert!(host.take().is_empty(), "kept before the release");

    let at = {
        cx.simulate_mouse_move(point(px(0.), at.y), MouseButton::Left, Modifiers::none());
        redraw(&shell, &view, cx);
        point(px(0.), at.y)
    };
    assert_eq!(width(&view, cx), widest(WIDE), "dragged all the way left");
    let column = view
        .read_with(cx, |view, _| view.composer_drawn.get())
        .unwrap();
    assert_eq!(f32::from(column.size.width), COLUMN_LEAST);

    cx.simulate_mouse_move(
        point(px(WIDE + 400.), at.y),
        MouseButton::Left,
        Modifiers::none(),
    );
    redraw(&shell, &view, cx);
    assert_eq!(width(&view, cx), RAIL_WIDTH, "dragged all the way right");

    let kept = widest(WIDE) - 150.;
    let at = point(line.center().x - px(kept - RAIL_WIDTH), at.y);
    cx.simulate_mouse_move(at, MouseButton::Left, Modifiers::none());
    redraw(&shell, &view, cx);
    release(at, &shell, &view, cx);
    assert_eq!(width(&view, cx), kept, "after the release");
    assert_eq!(host.take(), vec![format!("keep tiles width {kept}")]);
}

#[gpui::test]
fn the_kept_width_is_app_wide_and_fits_a_narrower_window(cx: &mut TestAppContext) {
    let (shell, host, view, cx) = staged(cx);
    stage_drawn(WIDE, &shell, &view, cx);
    let at = drag(-240., &shell, &view, cx);
    release(at, &shell, &view, cx);
    let kept = cx.update(|_, cx| cx.try_global::<TilesWidth>().map(|kept| kept.0));
    assert_eq!(kept, Some(RAIL_WIDTH + 240.));
    host.take();

    cx.update(|_, cx| cx.set_global(TilesWidth(RAIL_WIDTH + 100.)));
    redraw(&shell, &view, cx);
    assert_eq!(width(&view, cx), RAIL_WIDTH + 100., "as kept at launch");

    let narrow = RAIL_BREAKPOINT + 60.;
    stage_drawn(narrow, &shell, &view, cx);
    assert_eq!(width(&view, cx), widest(narrow), "in a narrower window");
    stage_drawn(WIDE, &shell, &view, cx);
    assert_eq!(width(&view, cx), RAIL_WIDTH + 100., "wide again");
    assert!(
        host.take()
            .iter()
            .all(|call| !call.starts_with("keep tiles"))
    );
}

#[gpui::test]
fn a_double_click_on_the_divider_puts_the_tiles_back_to_their_width(cx: &mut TestAppContext) {
    let (shell, host, view, cx) = staged(cx);
    stage_drawn(WIDE, &shell, &view, cx);
    let at = drag(-180., &shell, &view, cx);
    release(at, &shell, &view, cx);
    assert_eq!(width(&view, cx), RAIL_WIDTH + 180.);
    host.take();
    let line = divider(&view, cx).unwrap().center();
    cx.simulate_click(line, Modifiers::none());
    cx.simulate_event(MouseDownEvent {
        position: line,
        modifiers: Modifiers::none(),
        button: MouseButton::Left,
        click_count: 2,
        first_mouse: false,
    });
    cx.simulate_mouse_up(line, MouseButton::Left, Modifiers::none());
    redraw(&shell, &view, cx);
    assert_eq!(width(&view, cx), RAIL_WIDTH);
    assert_eq!(host.take(), vec![format!("keep tiles width {RAIL_WIDTH}")]);
}

#[gpui::test]
fn no_divider_where_the_tiles_arent_beside_the_conversation(cx: &mut TestAppContext) {
    let (shell, _, view, cx) = staged(cx);
    stage_drawn(RAIL_BREAKPOINT - 100., &shell, &view, cx);
    assert_eq!(divider(&view, cx), None, "under the breakpoint");

    stage_drawn(RAIL_BREAKPOINT, &shell, &view, cx);
    let at = drag(-200., &shell, &view, cx);
    assert_eq!(
        width(&view, cx),
        RAIL_WIDTH,
        "no room to widen at the breakpoint"
    );
    release(at, &shell, &view, cx);

    let mut talk = conversation(1);
    talk.tabs = Vec::new();
    shell.update(cx, |shell, cx| shell.set_conversation(Some(talk), cx));
    stage_drawn(WIDE, &shell, &view, cx);
    assert_eq!(divider(&view, cx), None, "with no pages");
}
