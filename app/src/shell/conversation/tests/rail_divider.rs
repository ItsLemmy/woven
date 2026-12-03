use gpui::{
    Bounds, Entity, Modifiers, MouseButton, MouseDownEvent, Pixels, Point, TestAppContext,
    VisualTestContext, point, px,
};

use super::{conversation, redraw, shown, stage_drawn};
use crate::shell::recorder::Recorder;
use crate::shell::{Shell, TilesWidth};
use crate::tokens::shell::conversation::{COLUMN_LEAST, INSET};
use crate::tokens::shell::task::{RAIL_BREAKPOINT, RAIL_EDGE, RAIL_HEAD, RAIL_WIDTH, TILE_PICTURE};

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

fn keeps(host: &Recorder) -> Vec<String> {
    let calls = host.take().into_iter();
    calls
        .filter(|call| call.starts_with("keep tiles"))
        .collect()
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
    assert_eq!(keeps(&host), vec![format!("keep tiles width {kept}")]);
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
    assert_eq!(keeps(&host), vec![format!("keep tiles width {RAIL_WIDTH}")]);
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

fn kept(cx: &mut VisualTestContext) -> Option<f32> {
    cx.update(|_, cx| cx.try_global::<TilesWidth>().map(|kept| kept.0))
}

fn dragging(view: &View, cx: &mut VisualTestContext) -> bool {
    view.read_with(cx, |view, _| view.dragging_rail())
}

fn area(view: &View, cx: &mut VisualTestContext) -> Bounds<Pixels> {
    view.read_with(cx, |view, _| view.drawn_at.get())
        .expect("no area")
}

#[gpui::test]
fn a_click_let_go_before_the_next_frame_ends_the_drag(cx: &mut TestAppContext) {
    let (shell, host, view, cx) = staged(cx);
    stage_drawn(WIDE, &shell, &view, cx);
    host.take();
    let line = divider(&view, cx).unwrap().center();
    cx.update(|window, cx| {
        for event in [
            gpui::PlatformInput::MouseDown(MouseDownEvent {
                position: line,
                modifiers: Modifiers::none(),
                button: MouseButton::Left,
                click_count: 1,
                first_mouse: false,
            }),
            gpui::PlatformInput::MouseUp(gpui::MouseUpEvent {
                position: line,
                modifiers: Modifiers::none(),
                button: MouseButton::Left,
                click_count: 1,
            }),
        ] {
            window.dispatch_event(event, cx);
        }
    });
    assert!(!dragging(&view, cx), "the drag outlived its click");
    cx.simulate_mouse_move(point(line.x - px(200.), line.y), None, Modifiers::none());
    redraw(&shell, &view, cx);
    assert_eq!(width(&view, cx), RAIL_WIDTH);
    assert!(
        host.take()
            .iter()
            .all(|call| !call.starts_with("keep tiles"))
    );
}

#[gpui::test]
fn a_move_with_the_button_up_ends_the_drag_where_it_was(cx: &mut TestAppContext) {
    let (shell, host, view, cx) = staged(cx);
    stage_drawn(WIDE, &shell, &view, cx);
    host.take();
    let at = drag(-100., &shell, &view, cx);
    cx.simulate_mouse_move(at, None, Modifiers::none());
    redraw(&shell, &view, cx);
    assert!(!dragging(&view, cx), "still dragging with the button up");
    assert_eq!(kept(cx), Some(RAIL_WIDTH + 100.));
    assert_eq!(
        keeps(&host),
        vec![format!("keep tiles width {}", RAIL_WIDTH + 100.)]
    );
}

#[gpui::test]
fn a_drag_ends_when_the_divider_goes(cx: &mut TestAppContext) {
    let (shell, host, view, cx) = staged(cx);
    stage_drawn(WIDE, &shell, &view, cx);
    drag(-100., &shell, &view, cx);
    stage_drawn(RAIL_BREAKPOINT - 100., &shell, &view, cx);
    assert!(!dragging(&view, cx), "dragging with no divider");
    stage_drawn(WIDE, &shell, &view, cx);
    assert_eq!(width(&view, cx), RAIL_WIDTH);
    assert!(
        host.take()
            .iter()
            .all(|call| !call.starts_with("keep tiles"))
    );
}

#[gpui::test]
fn a_click_without_a_move_keeps_the_width_the_window_had_no_room_for(cx: &mut TestAppContext) {
    let (shell, host, view, cx) = staged(cx);
    cx.update(|_, cx| cx.set_global(TilesWidth(600.)));
    let narrow = RAIL_BREAKPOINT + 120.;
    stage_drawn(narrow, &shell, &view, cx);
    assert_eq!(width(&view, cx), widest(narrow));
    host.take();
    let line = divider(&view, cx).unwrap().center();
    cx.simulate_mouse_down(line, MouseButton::Left, Modifiers::none());
    redraw(&shell, &view, cx);
    release(line, &shell, &view, cx);
    assert_eq!(kept(cx), Some(600.));
    assert!(
        host.take()
            .iter()
            .all(|call| !call.starts_with("keep tiles"))
    );
}

#[gpui::test]
fn a_drag_let_go_after_the_window_narrows_keeps_what_fits_now(cx: &mut TestAppContext) {
    let (shell, host, view, cx) = staged(cx);
    stage_drawn(WIDE, &shell, &view, cx);
    let at = drag(-2000., &shell, &view, cx);
    assert_eq!(width(&view, cx), widest(WIDE));
    let narrow = RAIL_BREAKPOINT + 120.;
    stage_drawn(narrow, &shell, &view, cx);
    host.take();
    release(at, &shell, &view, cx);
    assert_eq!(kept(cx), Some(widest(narrow)));
    assert_eq!(
        keeps(&host),
        vec![format!("keep tiles width {}", widest(narrow))]
    );
}

#[gpui::test]
fn tiles_dragged_wide_in_a_short_window_stay_inside_the_rail(cx: &mut TestAppContext) {
    let (shell, _, view, cx) = staged(cx);
    stage_drawn(WIDE, &shell, &view, cx);
    let window = cx.update(|window, _| window.viewport_size());
    cx.simulate_resize(gpui::size(window.width, px(480.)));
    for _ in 0..2 {
        redraw(&shell, &view, cx);
    }
    let room = area(&view, cx);
    let at = drag(-2000., &shell, &view, cx);
    let tall =
        (f32::from(room.size.height) - 2. * RAIL_EDGE - RAIL_HEAD) * RAIL_WIDTH / TILE_PICTURE;
    assert!(tall < widest(WIDE), "the window isn't short: {room:?}");
    assert_eq!(width(&view, cx), tall.floor());
    let tile = tiles(&view, cx)[0];
    let bottom = room.bottom() - px(RAIL_EDGE);
    assert!(tile.bottom() <= bottom, "{tile:?} below {bottom:?}");
    release(at, &shell, &view, cx);
}

#[gpui::test]
fn the_tiles_fit_a_narrower_window_a_frame_after_it_narrows(cx: &mut TestAppContext) {
    let (shell, _, view, cx) = staged(cx);
    cx.update(|_, cx| cx.set_global(TilesWidth(600.)));
    stage_drawn(WIDE, &shell, &view, cx);
    assert_eq!(width(&view, cx), 600.);
    let window = cx.update(|window, _| window.viewport_size());
    let beside = f32::from(window.width) - f32::from(area(&view, cx).size.width);
    let narrow = RAIL_BREAKPOINT + 120.;
    cx.simulate_resize(gpui::size(px(narrow + beside), window.height));
    cx.update(|window, cx| {
        let _ = window.draw(cx);
        window.simulate_next_frame(cx);
    });
    cx.run_until_parked();
    assert_eq!(width(&view, cx), widest(narrow));
}

#[gpui::test]
fn pictures_are_taken_for_the_kept_width_and_again_when_it_outgrows_them(cx: &mut TestAppContext) {
    use crate::shell::picture::PagePicture;
    use crate::tokens::shell::conversation::PICTURE_WIDTH;
    let (shell, host, view, cx) = staged(cx);
    stage_drawn(WIDE, &shell, &view, cx);
    let asked = host.picture_widths.take();
    assert!(!asked.is_empty());
    assert!(
        asked.iter().all(|(_, width)| *width == PICTURE_WIDTH),
        "{asked:?}"
    );
    let take = |wide: f32, cx: &mut VisualTestContext| {
        let requests: Vec<u64> = view.read_with(cx, |view, _| {
            view.pictures
                .iter()
                .map(|(_, request, _)| *request)
                .collect()
        });
        let taken = (2. * wide) as u32;
        for request in requests {
            shell.update(cx, |shell, cx| {
                let picture = PagePicture::from_bgra(vec![255; 4 * taken as usize], taken, 1);
                shell.page_pictured(request, picture, cx)
            });
        }
        redraw(&shell, &view, cx);
    };
    take(PICTURE_WIDTH, cx);

    let at = drag(-200., &shell, &view, cx);
    assert!(
        host.picture_widths.take().is_empty(),
        "pictures taken while dragging"
    );
    release(at, &shell, &view, cx);
    let mut retaken = host.picture_widths.take();
    retaken.sort_by_key(|(tab, _)| *tab);
    assert_eq!(
        retaken,
        vec![(30, RAIL_WIDTH + 200.), (31, RAIL_WIDTH + 200.)]
    );
    take(RAIL_WIDTH + 200., cx);

    let at = drag(100., &shell, &view, cx);
    release(at, &shell, &view, cx);
    assert!(
        host.picture_widths.take().is_empty(),
        "taken again narrower"
    );
}

#[gpui::test]
fn the_conversation_going_behind_a_page_ends_the_drag_at_the_kept_width(cx: &mut TestAppContext) {
    let (shell, host, view, cx) = staged(cx);
    stage_drawn(WIDE, &shell, &view, cx);
    host.take();
    drag(-200., &shell, &view, cx);
    assert_eq!(width(&view, cx), RAIL_WIDTH + 200.);
    let thumb = Bounds::new(point(px(400.), px(300.)), gpui::size(px(160.), px(100.)));
    cx.update(|_, cx| cx.set_reduce_motion(false));
    cx.update(|window, cx| {
        shell.update(cx, |shell, cx| {
            shell.watch_task_page(30, thumb, None, false, cx);
            shell.hold_task_page_going_back();
        });
        view.update(cx, |view, _| view.drawn.borrow_mut().clear());
        let _ = window.draw(cx);
    });
    assert!(!dragging(&view, cx), "still dragging behind the page");
    assert_eq!(divider(&view, cx), None, "a divider behind the page");
    assert_eq!(width(&view, cx), RAIL_WIDTH);
    assert!(
        host.take()
            .iter()
            .all(|call| !call.starts_with("keep tiles"))
    );
}

#[gpui::test]
fn a_page_taking_the_whole_task_area_ends_the_drag(cx: &mut TestAppContext) {
    let (shell, host, view, cx) = staged(cx);
    stage_drawn(WIDE, &shell, &view, cx);
    host.take();
    drag(-200., &shell, &view, cx);
    cx.update(|window, cx| {
        shell.update(cx, |shell, cx| {
            shell.open_needing_page(30, cx);
            shell.page_fullscreen = true;
        });
        view.update(cx, |view, _| view.drawn.borrow_mut().clear());
        let _ = window.draw(cx);
    });
    assert!(tiles(&view, cx).is_empty(), "the conversation was drawn");
    assert!(!dragging(&view, cx), "the drag outlived the conversation");
    assert!(
        host.take()
            .iter()
            .all(|call| !call.starts_with("keep tiles"))
    );
}

#[gpui::test]
fn pictures_still_coming_and_other_windows_are_taken_again_for_a_wider_kept_width(
    cx: &mut TestAppContext,
) {
    use crate::tokens::shell::conversation::PICTURE_WIDTH;
    let (shell, host, view, cx) = staged(cx);
    stage_drawn(WIDE, &shell, &view, cx);
    assert!(!host.picture_widths.take().is_empty());
    let unpictured = view.read_with(cx, |view, _| view.pictures[1].1);
    shell.update(cx, |shell, cx| shell.page_pictured(unpictured, None, cx));
    redraw(&shell, &view, cx);

    let at = drag(-200., &shell, &view, cx);
    release(at, &shell, &view, cx);
    assert_eq!(host.picture_widths.take(), vec![(30, RAIL_WIDTH + 200.)]);

    cx.update(|_, cx| {
        cx.set_global(TilesWidth(RAIL_WIDTH + 300.));
        cx.refresh_windows();
    });
    cx.run_until_parked();
    assert_eq!(host.picture_widths.take(), vec![(30, RAIL_WIDTH + 300.)]);

    cx.update(|_, cx| {
        cx.set_global(TilesWidth(RAIL_WIDTH));
        cx.refresh_windows();
    });
    cx.run_until_parked();
    assert!(
        host.picture_widths.take().is_empty(),
        "taken again narrower"
    );
    assert!(PICTURE_WIDTH > RAIL_WIDTH);
}

#[gpui::test]
fn tiles_kept_wider_than_a_new_conversation_has_room_for_fit_it_a_frame_later(
    cx: &mut TestAppContext,
) {
    let (shell, _, cx) = shown(cx);
    cx.simulate_resize(gpui::size(px(1250.), px(900.)));
    cx.run_until_parked();
    cx.update(|_, cx| cx.set_global(TilesWidth(600.)));
    let view = talk(&shell, cx);
    cx.update(|window, cx| {
        let _ = window.draw(cx);
        window.simulate_next_frame(cx);
    });
    cx.run_until_parked();
    let room = f32::from(area(&view, cx).size.width);
    assert!(widest(room) < 600., "the window has room for 600: {room}");
    assert_eq!(width(&view, cx), widest(room));
}
