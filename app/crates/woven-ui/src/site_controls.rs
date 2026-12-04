use std::rc::Rc;

use gpui::{AnyElement, App, FontWeight, SharedString, Window, div, prelude::*, px, rgba};

use crate::cell::{Cell, Look, link};
use crate::model;
use crate::tokens::{Theme, size, space, text};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Security {
    Secure,
    NotSecure,
    Local,
}

impl Security {
    pub fn of(url: &str) -> Security {
        let scheme = url.split_once("://").map(|(scheme, _)| scheme);
        let local = matches!(model::host(url), "localhost" | "127.0.0.1" | "[::1]");
        match scheme {
            Some("https" | "wss") => Security::Secure,
            Some("http" | "ws") if !local => Security::NotSecure,
            _ => Security::Local,
        }
    }

    fn label(self) -> &'static str {
        match self {
            Security::Secure => "Connection is secure",
            Security::NotSecure => "Not secure",
            Security::Local => "Local page",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Permission {
    Camera,
    Microphone,
    Location,
    Notifications,
}

impl Permission {
    fn label(self) -> &'static str {
        match self {
            Permission::Camera => "Camera",
            Permission::Microphone => "Microphone",
            Permission::Location => "Location",
            Permission::Notifications => "Notifications",
        }
    }

    fn icon(self) -> &'static str {
        match self {
            Permission::Camera => "◉",
            Permission::Microphone => "◎",
            Permission::Location => "⌖",
            Permission::Notifications => "◔",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Grant {
    Ask,
    Allowed,
    Blocked,
}

pub const ZOOM_STEPS: [u16; 17] = [
    25, 33, 50, 67, 75, 80, 90, 100, 110, 125, 150, 175, 200, 250, 300, 400, 500,
];
pub const ZOOM_RESET: u16 = 100;

pub fn zoom_in(zoom: u16) -> u16 {
    (ZOOM_STEPS.into_iter())
        .find(|&step| step > zoom)
        .unwrap_or(ZOOM_STEPS[ZOOM_STEPS.len() - 1])
}

pub fn zoom_out(zoom: u16) -> u16 {
    (ZOOM_STEPS.into_iter().rev())
        .find(|&step| step < zoom)
        .unwrap_or(ZOOM_STEPS[0])
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Site {
    pub security: Security,
    pub shield: bool,
    pub blocked: u32,
    pub zoom: u16,
    pub grants: Vec<(Permission, Grant)>,
}

impl Default for Site {
    fn default() -> Self {
        Self {
            security: Security::Local,
            shield: true,
            blocked: 0,
            zoom: ZOOM_RESET,
            grants: Vec::new(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    Shield(bool),
    Zoom(u16),
    Grant(Permission, Grant),
    ClearData,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Row {
    Security(Security),
    Shield { on: bool, blocked: u32 },
    Zoom(u16),
    Grant(Permission, Grant),
    Clear { armed: bool },
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Controls {
    site: Site,
    clearing: bool,
}

impl Controls {
    pub fn site(&self) -> &Site {
        &self.site
    }

    pub fn set(&mut self, site: Site) {
        self.site = site;
    }

    pub fn disarm(&mut self) {
        self.clearing = false;
    }

    pub fn change(&mut self, change: Change) -> Option<Change> {
        if change != Change::ClearData {
            self.clearing = false;
        }
        match change {
            Change::Shield(on) => self.site.shield = on,
            Change::Zoom(zoom) => self.site.zoom = zoom,
            Change::Grant(permission, grant) => {
                self.site.grants.retain(|(each, _)| *each != permission);
                if grant != Grant::Ask {
                    self.site.grants.push((permission, grant));
                }
            }
            Change::ClearData => {
                self.clearing = !self.clearing;
                if self.clearing {
                    return None;
                }
            }
        }
        Some(change)
    }

    pub fn rows(&self) -> Vec<Row> {
        let site = &self.site;
        let mut rows = vec![
            Row::Security(site.security),
            Row::Shield {
                on: site.shield,
                blocked: site.blocked,
            },
            Row::Zoom(site.zoom),
        ];
        rows.extend((site.grants.iter()).map(|&(permission, grant)| Row::Grant(permission, grant)));
        rows.push(Row::Clear {
            armed: self.clearing,
        });
        rows
    }
}

pub type OnChange = Rc<dyn Fn(Change, &mut Window, &mut App)>;

fn send(
    on: &OnChange,
    change: Change,
) -> impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static {
    let on = on.clone();
    move |_, window, cx| on(change, window, cx)
}

pub fn toggle(
    id: impl Into<gpui::ElementId>,
    theme: &'static Theme,
    on: bool,
    flip: impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let knob = size::TOGGLE_HEIGHT - 4.;
    div()
        .id(id)
        .flex_none()
        .relative()
        .ml(px(3.))
        .w(px(size::TOGGLE_WIDTH))
        .h(px(size::TOGGLE_HEIGHT))
        .rounded(px(size::TOGGLE_HEIGHT / 2.))
        .bg(rgba(match on {
            true => theme.ink,
            false => theme.fill2,
        }))
        .child(
            div()
                .absolute()
                .top(px(2.))
                .left(px(match on {
                    true => size::TOGGLE_WIDTH - knob - 2.,
                    false => 2.,
                }))
                .size(px(knob))
                .rounded(px(knob / 2.))
                .bg(rgba(match on {
                    true => theme.glass_solid,
                    false => theme.lift,
                })),
        )
        .on_click(move |event, window, cx| {
            cx.stop_propagation();
            flip(event, window, cx);
        })
}

fn step(
    id: &'static str,
    theme: &'static Theme,
    glyph: &'static str,
    on_click: impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    div()
        .id(id)
        .flex_none()
        .size(px(size::STEP))
        .rounded(px(size::STEP / 2.))
        .flex()
        .items_center()
        .justify_center()
        .bg(rgba(theme.fill))
        .hover(|step| step.bg(rgba(theme.fill2)))
        .text_size(px(text::CUE))
        .text_color(rgba(theme.ink2))
        .child(glyph)
        .on_click(move |event, window, cx| {
            cx.stop_propagation();
            on_click(event, window, cx);
        })
}

pub fn strip(
    controls: &Controls,
    theme: &'static Theme,
    width: f32,
    on: &OnChange,
) -> Vec<AnyElement> {
    (controls.rows().into_iter())
        .map(|row| match row {
            Row::Security(security) => {
                Cell::new("site-security", theme, width, "⊙", security.label()).into_any_element()
            }
            Row::Shield {
                on: shield,
                blocked,
            } => {
                let cell = Cell::new("site-shield", theme, width, "◈", "Shield");
                let cell = match blocked {
                    0 => cell,
                    blocked => cell.cue(format!("{blocked} blocked"), theme.ink3),
                };
                cell.trail(toggle(
                    "site-shield-toggle",
                    theme,
                    shield,
                    send(on, Change::Shield(!shield)),
                ))
                .on_click(send(on, Change::Shield(!shield)))
                .into_any_element()
            }
            Row::Zoom(zoom) => {
                let cell = Cell::new("site-zoom", theme, width, "±", "Zoom");
                let cell = match zoom == ZOOM_RESET {
                    true => cell,
                    false => cell.trail(link(
                        "site-zoom-reset",
                        theme,
                        "Reset",
                        send(on, Change::Zoom(ZOOM_RESET)),
                    )),
                };
                cell.trail(
                    div()
                        .flex_none()
                        .ml(px(3.))
                        .flex()
                        .items_center()
                        .gap(px(3.))
                        .child(step(
                            "site-zoom-out",
                            theme,
                            "−",
                            send(on, Change::Zoom(zoom_out(zoom))),
                        ))
                        .child(
                            div()
                                .w(px(40.))
                                .flex()
                                .justify_center()
                                .text_size(px(text::HOST))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(rgba(theme.ink2))
                                .child(SharedString::from(format!("{zoom}%"))),
                        )
                        .child(step(
                            "site-zoom-in",
                            theme,
                            "+",
                            send(on, Change::Zoom(zoom_in(zoom))),
                        )),
                )
                .into_any_element()
            }
            Row::Grant(permission, grant) => {
                let cue = match grant {
                    Grant::Allowed => "Allowed",
                    Grant::Blocked => "Blocked",
                    Grant::Ask => "Ask",
                };
                Cell::new(
                    ("site-grant", permission as usize),
                    theme,
                    width,
                    permission.icon(),
                    permission.label(),
                )
                .cue(cue, theme.ink3)
                .trail(link(
                    ("site-grant-reset", permission as usize),
                    theme,
                    "Reset",
                    send(on, Change::Grant(permission, Grant::Ask)),
                ))
                .into_any_element()
            }
            Row::Clear { armed } => {
                let cell = Cell::new("site-clear", theme, width, "⌫", "Clear site data")
                    .look(Look::Quiet)
                    .on_click(send(on, Change::ClearData));
                match armed {
                    true => cell.cue("Click again to clear", theme.ink2),
                    false => cell,
                }
                .into_any_element()
            }
        })
        .collect()
}

pub fn strip_height(controls: &Controls) -> f32 {
    let rows = controls.rows().len() as f32;
    rows * size::CELL + (rows - 1.) * space::LIST_GAP
}

#[cfg(test)]
mod tests {
    use super::*;

    fn controls(site: Site) -> Controls {
        let mut controls = Controls::default();
        controls.set(site);
        controls
    }

    #[test]
    fn security_reads_the_scheme_and_treats_loopback_as_local() {
        assert_eq!(Security::of("https://github.com/"), Security::Secure);
        assert_eq!(Security::of("http://example.com"), Security::NotSecure);
        assert_eq!(Security::of("http://localhost:3000/"), Security::Local);
        assert_eq!(Security::of("http://127.0.0.1/"), Security::Local);
        assert_eq!(Security::of("file:///tmp/a.html"), Security::Local);
        assert_eq!(Security::of(""), Security::Local);
    }

    #[test]
    fn zoom_steps_up_and_down_and_stops_at_either_end() {
        assert_eq!(zoom_in(100), 110);
        assert_eq!(zoom_out(100), 90);
        assert_eq!(zoom_in(105), 110, "an odd zoom snaps to the next step");
        assert_eq!(zoom_out(105), 100);
        assert_eq!(zoom_in(500), 500);
        assert_eq!(zoom_out(25), 25);
        assert!(ZOOM_STEPS.contains(&ZOOM_RESET));
    }

    #[test]
    fn the_shield_toggles_both_ways() {
        let mut controls = Controls::default();
        assert_eq!(
            controls.change(Change::Shield(false)),
            Some(Change::Shield(false))
        );
        assert!(!controls.site().shield);
        controls.change(Change::Shield(true));
        assert!(controls.site().shield);
    }

    #[test]
    fn a_granted_permission_shows_a_row_and_reset_takes_it_away() {
        let mut controls = controls(Site {
            grants: vec![(Permission::Camera, Grant::Allowed)],
            ..Default::default()
        });
        assert!((controls.rows()).contains(&Row::Grant(Permission::Camera, Grant::Allowed)));
        assert_eq!(
            controls.change(Change::Grant(Permission::Camera, Grant::Ask)),
            Some(Change::Grant(Permission::Camera, Grant::Ask))
        );
        assert!(
            !(controls.rows().iter()).any(|row| matches!(row, Row::Grant(..))),
            "asking again is the resting state, so it draws no row"
        );
        controls.change(Change::Grant(Permission::Location, Grant::Blocked));
        controls.change(Change::Grant(Permission::Location, Grant::Allowed));
        assert_eq!(
            controls.site().grants,
            [(Permission::Location, Grant::Allowed)],
            "one row per permission"
        );
    }

    #[test]
    fn clearing_site_data_takes_a_second_click_and_anything_else_disarms_it() {
        let mut controls = Controls::default();
        assert_eq!(controls.change(Change::ClearData), None);
        assert!(controls.rows().contains(&Row::Clear { armed: true }));
        controls.change(Change::Zoom(110));
        assert!(controls.rows().contains(&Row::Clear { armed: false }));
        controls.change(Change::ClearData);
        assert_eq!(controls.change(Change::ClearData), Some(Change::ClearData));
        assert!(controls.rows().contains(&Row::Clear { armed: false }));
        controls.change(Change::ClearData);
        controls.disarm();
        assert!(controls.rows().contains(&Row::Clear { armed: false }));
    }

    #[test]
    fn the_strip_reads_security_shield_zoom_grants_then_clear() {
        let controls = controls(Site {
            security: Security::Secure,
            blocked: 14,
            zoom: 125,
            grants: vec![(Permission::Microphone, Grant::Blocked)],
            ..Default::default()
        });
        assert_eq!(
            controls.rows(),
            [
                Row::Security(Security::Secure),
                Row::Shield {
                    on: true,
                    blocked: 14
                },
                Row::Zoom(125),
                Row::Grant(Permission::Microphone, Grant::Blocked),
                Row::Clear { armed: false },
            ]
        );
        assert_eq!(strip_height(&controls), 5. * 34. + 4. * 2.);
    }
}
