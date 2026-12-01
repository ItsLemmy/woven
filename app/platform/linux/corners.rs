use std::cell::RefCell;

use x11rb::{
    connection::Connection as _,
    protocol::{
        shape::{self, ConnectionExt as _},
        xproto::{self, ConnectionExt as _},
    },
    rust_connection::RustConnection,
};

thread_local! {
    static CONNECTION: RefCell<Option<RustConnection>> = const { RefCell::new(None) };
    static CLIPPED: RefCell<Vec<(u32, [u32; 3])>> = const { RefCell::new(Vec::new()) };
}

fn rounded_rows(width: u16, height: u16, radius: u16) -> Vec<xproto::Rectangle> {
    let radius = radius.min(width / 2).min(height / 2);
    let inset = |row: u16| {
        let up = f64::from(radius) - f64::from(row) - 0.5;
        let across = (f64::from(radius).powi(2) - up.powi(2)).max(0.).sqrt();
        radius - across.round() as u16
    };
    let row = |y: i16, from_top: u16| {
        let inset = inset(from_top);
        xproto::Rectangle {
            x: inset as i16,
            y,
            width: width - 2 * inset,
            height: 1,
        }
    };
    let mut rows: Vec<_> = (0..radius).map(|at| row(at as i16, at)).collect();
    rows.push(xproto::Rectangle {
        x: 0,
        y: radius as i16,
        width,
        height: height - 2 * radius,
    });
    rows.extend((0..radius).map(|at| row((height - 1 - at) as i16, at)));
    rows
}

pub(crate) fn clip(window: u32, radius: u16) {
    CONNECTION.with_borrow_mut(|connection| {
        if connection.is_none() {
            *connection = x11rb::connect(None).ok().map(|(connection, _)| connection);
        }
        let Some(connection) = connection.as_ref() else {
            return;
        };
        let Some(geometry) = (connection.get_geometry(window).ok()).and_then(|c| c.reply().ok())
        else {
            return;
        };
        let state = [geometry.width.into(), geometry.height.into(), radius.into()];
        let unchanged = CLIPPED.with_borrow_mut(|clipped| {
            match clipped.iter_mut().find(|(each, _)| *each == window) {
                Some((_, kept)) => std::mem::replace(kept, state) == state,
                None => {
                    clipped.push((window, state));
                    false
                }
            }
        });
        if unchanged {
            return;
        }
        let sent = match radius {
            0 => connection.shape_mask(
                shape::SO::SET,
                shape::SK::BOUNDING,
                window,
                0,
                0,
                x11rb::NONE,
            ),
            _ => connection.shape_rectangles(
                shape::SO::SET,
                shape::SK::BOUNDING,
                xproto::ClipOrdering::UNSORTED,
                window,
                0,
                0,
                &rounded_rows(geometry.width, geometry.height, radius),
            ),
        };
        if sent.is_ok() {
            connection.flush().ok();
        }
    });
}
