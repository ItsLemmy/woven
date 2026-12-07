use gpui::{Bounds, Edges, Pixels, Size, point, px, size};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Side {
    Top,
    Right,
    Bottom,
    Left,
}

impl Side {
    pub fn is_vertical(self) -> bool {
        matches!(self, Side::Top | Side::Bottom)
    }

    pub fn opposite(self) -> Self {
        match self {
            Side::Top => Side::Bottom,
            Side::Bottom => Side::Top,
            Side::Left => Side::Right,
            Side::Right => Side::Left,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Align {
    Start,
    Center,
    End,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Placement {
    pub side: Side,
    pub align: Align,
}

impl Placement {
    pub const fn new(side: Side, align: Align) -> Self {
        Self { side, align }
    }

    pub const TOP: Self = Self::new(Side::Top, Align::Center);
    pub const TOP_START: Self = Self::new(Side::Top, Align::Start);
    pub const TOP_END: Self = Self::new(Side::Top, Align::End);
    pub const RIGHT: Self = Self::new(Side::Right, Align::Center);
    pub const RIGHT_START: Self = Self::new(Side::Right, Align::Start);
    pub const RIGHT_END: Self = Self::new(Side::Right, Align::End);
    pub const BOTTOM: Self = Self::new(Side::Bottom, Align::Center);
    pub const BOTTOM_START: Self = Self::new(Side::Bottom, Align::Start);
    pub const BOTTOM_END: Self = Self::new(Side::Bottom, Align::End);
    pub const LEFT: Self = Self::new(Side::Left, Align::Center);
    pub const LEFT_START: Self = Self::new(Side::Left, Align::Start);
    pub const LEFT_END: Self = Self::new(Side::Left, Align::End);

    pub const ALL: [Self; 12] = [
        Self::TOP,
        Self::TOP_START,
        Self::TOP_END,
        Self::RIGHT,
        Self::RIGHT_START,
        Self::RIGHT_END,
        Self::BOTTOM,
        Self::BOTTOM_START,
        Self::BOTTOM_END,
        Self::LEFT,
        Self::LEFT_START,
        Self::LEFT_END,
    ];

    pub fn flipped(self) -> Self {
        Self::new(self.side.opposite(), self.align)
    }

    pub fn mirrored(self, rtl: bool) -> Self {
        let align = match (rtl && self.side.is_vertical(), self.align) {
            (true, Align::Start) => Align::End,
            (true, Align::End) => Align::Start,
            (_, align) => align,
        };
        Self::new(self.side, align)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Collision {
    pub flip: bool,
    pub shift: bool,
    pub clamp_size: bool,
    pub padding: Edges<Pixels>,
}

impl Default for Collision {
    fn default() -> Self {
        Self {
            flip: true,
            shift: true,
            clamp_size: true,
            padding: Edges::all(px(8.)),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct PlaceInput {
    pub anchor: Bounds<Pixels>,
    pub floating: Size<Pixels>,
    pub boundary: Bounds<Pixels>,
    pub placement: Placement,
    pub side_offset: Pixels,
    pub align_offset: Pixels,
    pub collision: Collision,
    pub rtl: bool,
    pub arrow: Option<Pixels>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placed {
    pub bounds: Bounds<Pixels>,
    pub placement: Placement,
    pub available: Size<Pixels>,
    pub arrow_offset: Option<Pixels>,
    pub anchor_hidden: bool,
}

impl PlaceInput {
    pub fn new(anchor: Bounds<Pixels>, floating: Size<Pixels>, boundary: Bounds<Pixels>) -> Self {
        Self {
            anchor,
            floating,
            boundary,
            placement: Placement::BOTTOM,
            side_offset: px(0.),
            align_offset: px(0.),
            collision: Collision::default(),
            rtl: false,
            arrow: None,
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct Rect {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
}

impl Rect {
    fn of(bounds: Bounds<Pixels>) -> Self {
        Self {
            x: bounds.origin.x.as_f32(),
            y: bounds.origin.y.as_f32(),
            w: bounds.size.width.as_f32(),
            h: bounds.size.height.as_f32(),
        }
    }

    fn inset(self, by: &Edges<Pixels>) -> Self {
        let (left, top) = (by.left.as_f32(), by.top.as_f32());
        Self {
            x: self.x + left,
            y: self.y + top,
            w: (self.w - left - by.right.as_f32()).max(0.),
            h: (self.h - top - by.bottom.as_f32()).max(0.),
        }
    }

    fn right(self) -> f32 {
        self.x + self.w
    }

    fn bottom(self) -> f32 {
        self.y + self.h
    }

    fn cross(self, side: Side) -> (f32, f32) {
        if side.is_vertical() {
            (self.x, self.w)
        } else {
            (self.y, self.h)
        }
    }

    fn apart(self, other: Rect) -> bool {
        self.right() < other.x
            || self.x > other.right()
            || self.bottom() < other.y
            || self.y > other.bottom()
    }
}

pub fn place(input: &PlaceInput) -> Placed {
    let anchor = Rect::of(input.anchor);
    let outer = Rect::of(input.boundary);
    let inner = outer.inset(&input.collision.padding);
    let gap = input.side_offset.as_f32();
    let room = |side: Side| match side {
        Side::Top => anchor.y - gap - inner.y,
        Side::Bottom => inner.bottom() - anchor.bottom() - gap,
        Side::Left => anchor.x - gap - inner.x,
        Side::Right => inner.right() - anchor.right() - gap,
    };
    let (mut w, mut h) = (
        input.floating.width.as_f32(),
        input.floating.height.as_f32(),
    );
    let need = |side: Side| if side.is_vertical() { h } else { w };
    let wanted = input.placement.side;
    let side = match input.collision.flip {
        true if room(wanted) >= need(wanted) => wanted,
        true if room(wanted.opposite()) >= need(wanted.opposite())
            || room(wanted.opposite()) > room(wanted) =>
        {
            wanted.opposite()
        }
        _ => wanted,
    };
    let main_room = room(side).max(0.);
    let available = match side.is_vertical() {
        true => (inner.w, main_room),
        false => (main_room, inner.h),
    };
    if input.collision.clamp_size {
        w = w.min(available.0);
        h = h.min(available.1);
    }
    let length = if side.is_vertical() { w } else { h };
    let (anchor_start, anchor_length) = anchor.cross(side);
    let physical = input.placement.mirrored(input.rtl);
    let backwards = input.rtl && side.is_vertical();
    let shove = input.align_offset.as_f32();
    let mut cross = match physical.align {
        Align::Start => anchor_start + shove,
        Align::Center if backwards => anchor_start + (anchor_length - length) / 2. - shove,
        Align::Center => anchor_start + (anchor_length - length) / 2. + shove,
        Align::End => anchor_start + anchor_length - length - shove,
    };
    if input.collision.shift {
        let (low, span) = inner.cross(side);
        let high = low + span - length;
        cross = if high >= low {
            cross.clamp(low, high)
        } else {
            low
        };
    }
    let main = match side {
        Side::Top => anchor.y - gap - h,
        Side::Bottom => anchor.bottom() + gap,
        Side::Left => anchor.x - gap - w,
        Side::Right => anchor.right() + gap,
    };
    let (x, y) = match side.is_vertical() {
        true => (cross, main),
        false => (main, cross),
    };
    let arrow_offset = input.arrow.map(|arrow| {
        let arrow = arrow.as_f32();
        let centre = anchor_start + anchor_length / 2. - cross - arrow / 2.;
        px(centre.clamp(0., (length - arrow).max(0.)))
    });
    Placed {
        bounds: Bounds::new(point(px(x), px(y)), size(px(w), px(h))),
        placement: Placement::new(side, input.placement.align),
        available: size(px(available.0), px(available.1)),
        arrow_offset,
        anchor_hidden: anchor.apart(outer),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(x: f32, y: f32, w: f32, h: f32) -> Bounds<Pixels> {
        Bounds::new(point(px(x), px(y)), size(px(w), px(h)))
    }

    fn free() -> Collision {
        Collision {
            flip: false,
            shift: false,
            clamp_size: false,
            padding: Edges::all(px(0.)),
        }
    }

    fn input(anchor: Bounds<Pixels>, placement: Placement) -> PlaceInput {
        PlaceInput {
            placement,
            side_offset: px(4.),
            collision: free(),
            ..PlaceInput::new(anchor, size(px(60.), px(30.)), rect(0., 0., 400., 400.))
        }
    }

    fn origin(placed: &Placed) -> (f32, f32) {
        (
            placed.bounds.origin.x.as_f32(),
            placed.bounds.origin.y.as_f32(),
        )
    }

    fn expected(placement: Placement) -> (f32, f32) {
        match placement {
            Placement::TOP => (190., 166.),
            Placement::TOP_START => (200., 166.),
            Placement::TOP_END => (180., 166.),
            Placement::BOTTOM => (190., 224.),
            Placement::BOTTOM_START => (200., 224.),
            Placement::BOTTOM_END => (180., 224.),
            Placement::RIGHT => (244., 195.),
            Placement::RIGHT_START => (244., 200.),
            Placement::RIGHT_END => (244., 190.),
            Placement::LEFT => (136., 195.),
            Placement::LEFT_START => (136., 200.),
            Placement::LEFT_END => (136., 190.),
        }
    }

    #[test]
    fn twelve_placements_cover_every_side_and_alignment() {
        let seen: std::collections::HashSet<Placement> = Placement::ALL.into_iter().collect();
        assert_eq!(seen.len(), 12);
        for side in [Side::Top, Side::Right, Side::Bottom, Side::Left] {
            assert_eq!(side.opposite().opposite(), side);
            assert_ne!(side.opposite(), side);
        }
    }

    #[test]
    fn flipping_a_placement_keeps_its_alignment() {
        for placement in Placement::ALL {
            let flipped = placement.flipped();
            assert_eq!(flipped.side, placement.side.opposite());
            assert_eq!(flipped.align, placement.align);
            assert_eq!(flipped.flipped(), placement);
        }
    }

    #[test]
    fn each_placement_sits_on_its_side_with_its_alignment_and_gap() {
        let anchor = rect(200., 200., 40., 20.);
        for placement in Placement::ALL {
            let placed = place(&input(anchor, placement));
            assert_eq!(origin(&placed), expected(placement), "{placement:?}");
            assert_eq!(placed.placement, placement);
            assert_eq!(placed.bounds.size, size(px(60.), px(30.)));
            assert!(!placed.anchor_hidden);
        }
    }

    #[test]
    fn collision_handling_leaves_a_placement_that_fits_alone() {
        let anchor = rect(200., 200., 40., 20.);
        for placement in Placement::ALL {
            let placed = place(&PlaceInput {
                collision: Collision::default(),
                ..input(anchor, placement)
            });
            assert_eq!(origin(&placed), expected(placement), "{placement:?}");
            assert_eq!(placed.placement, placement);
        }
    }

    fn crowding(side: Side) -> Bounds<Pixels> {
        match side {
            Side::Top => rect(200., 10., 40., 20.),
            Side::Bottom => rect(200., 370., 40., 20.),
            Side::Left => rect(10., 200., 40., 20.),
            Side::Right => rect(350., 200., 40., 20.),
        }
    }

    #[test]
    fn each_placement_flips_to_the_opposite_side_when_it_does_not_fit() {
        for placement in Placement::ALL {
            let anchor = crowding(placement.side);
            let flipping = PlaceInput {
                collision: Collision {
                    flip: true,
                    ..free()
                },
                ..input(anchor, placement)
            };
            let placed = place(&flipping);
            assert_eq!(placed.placement, placement.flipped(), "{placement:?}");
            let unflipped = place(&input(anchor, placement.flipped()));
            assert_eq!(placed.bounds, unflipped.bounds, "{placement:?}");
            let staying = place(&input(anchor, placement));
            assert_eq!(staying.placement, placement, "{placement:?} without flip");
        }
    }

    #[test]
    fn when_neither_side_fits_it_takes_the_roomier_one() {
        let boundary = rect(0., 0., 400., 100.);
        let anchor = rect(200., 30., 40., 20.);
        let placed = place(&PlaceInput {
            boundary,
            floating: size(px(60.), px(80.)),
            collision: Collision {
                flip: true,
                ..free()
            },
            ..input(anchor, Placement::TOP)
        });
        assert_eq!(placed.placement, Placement::BOTTOM);
        let even = place(&PlaceInput {
            boundary,
            anchor: rect(200., 40., 40., 20.),
            floating: size(px(60.), px(80.)),
            collision: Collision {
                flip: true,
                ..free()
            },
            ..input(anchor, Placement::TOP)
        });
        assert_eq!(
            even.placement,
            Placement::TOP,
            "a tie keeps the wanted side"
        );
    }

    #[test]
    fn each_placement_shifts_along_its_edge_to_stay_inside_the_padding() {
        let padding = Edges::all(px(8.));
        for placement in Placement::ALL {
            let anchor = match placement.side.is_vertical() {
                true => rect(0., 200., 20., 20.),
                false => rect(200., 0., 20., 20.),
            };
            let placed = place(&PlaceInput {
                collision: Collision {
                    shift: true,
                    padding,
                    ..free()
                },
                ..input(anchor, placement)
            });
            let (x, y) = origin(&placed);
            match placement.side.is_vertical() {
                true => assert_eq!(x, 8., "{placement:?}"),
                false => assert_eq!(y, 8., "{placement:?}"),
            }
            let far = match placement.side.is_vertical() {
                true => rect(390., 200., 10., 20.),
                false => rect(200., 390., 20., 10.),
            };
            let placed = place(&PlaceInput {
                collision: Collision {
                    shift: true,
                    padding,
                    ..free()
                },
                ..input(far, placement)
            });
            let (x, y) = origin(&placed);
            match placement.side.is_vertical() {
                true => assert_eq!(x, 400. - 8. - 60., "{placement:?}"),
                false => assert_eq!(y, 400. - 8. - 30., "{placement:?}"),
            }
        }
    }

    #[test]
    fn each_placement_clamps_its_size_to_the_room_it_has() {
        for placement in Placement::ALL {
            let anchor = rect(180., 180., 40., 40.);
            let placed = place(&PlaceInput {
                floating: size(px(500.), px(500.)),
                collision: Collision {
                    clamp_size: true,
                    ..free()
                },
                ..input(anchor, placement)
            });
            let room = 180. - 4.;
            let want = match placement.side.is_vertical() {
                true => size(px(400.), px(room)),
                false => size(px(room), px(400.)),
            };
            assert_eq!(placed.available, want, "{placement:?}");
            assert_eq!(placed.bounds.size, want, "{placement:?}");
        }
    }

    #[test]
    fn available_space_never_goes_negative() {
        let placed = place(&PlaceInput {
            collision: Collision {
                clamp_size: true,
                ..free()
            },
            ..input(rect(200., 0., 40., 20.), Placement::TOP)
        });
        assert_eq!(placed.available.height, px(0.));
        assert_eq!(placed.bounds.size.height, px(0.));
    }

    #[test]
    fn right_to_left_mirrors_start_and_end_on_the_top_and_bottom() {
        let anchor = rect(200., 200., 40., 20.);
        for placement in Placement::ALL {
            let placed = place(&PlaceInput {
                rtl: true,
                ..input(anchor, placement)
            });
            assert_eq!(placed.placement, placement, "{placement:?}");
            let mirror = match (placement.side.is_vertical(), placement.align) {
                (true, Align::Start) => Placement::new(placement.side, Align::End),
                (true, Align::End) => Placement::new(placement.side, Align::Start),
                _ => placement,
            };
            assert_eq!(origin(&placed), expected(mirror), "{placement:?}");
        }
    }

    #[test]
    fn right_to_left_flips_still_work_and_keep_the_mirror() {
        let anchor = crowding(Side::Bottom);
        let placed = place(&PlaceInput {
            rtl: true,
            collision: Collision {
                flip: true,
                ..free()
            },
            ..input(anchor, Placement::BOTTOM_START)
        });
        assert_eq!(placed.placement, Placement::TOP_START);
        assert_eq!(origin(&placed).0, 200. + 40. - 60.);
    }

    #[test]
    fn align_offset_moves_inward_from_an_edge_and_forward_from_the_centre() {
        let anchor = rect(200., 200., 40., 20.);
        let nudged = |placement, rtl| {
            origin(&place(&PlaceInput {
                align_offset: px(5.),
                rtl,
                ..input(anchor, placement)
            }))
        };
        assert_eq!(nudged(Placement::BOTTOM_START, false).0, 205.);
        assert_eq!(nudged(Placement::BOTTOM_END, false).0, 175.);
        assert_eq!(nudged(Placement::BOTTOM, false).0, 195.);
        assert_eq!(nudged(Placement::BOTTOM, true).0, 185.);
        assert_eq!(nudged(Placement::BOTTOM_START, true).0, 175.);
        assert_eq!(nudged(Placement::RIGHT_START, true).1, 205.);
        assert_eq!(nudged(Placement::LEFT_END, false).1, 185.);
    }

    #[test]
    fn the_arrow_points_at_the_anchor_centre_and_stays_on_the_surface() {
        let anchor = rect(200., 200., 40., 20.);
        let arrowed = |anchor, placement| {
            place(&PlaceInput {
                arrow: Some(px(10.)),
                collision: Collision::default(),
                ..input(anchor, placement)
            })
            .arrow_offset
        };
        assert_eq!(arrowed(anchor, Placement::BOTTOM), Some(px(25.)));
        assert_eq!(arrowed(anchor, Placement::BOTTOM_START), Some(px(15.)));
        assert_eq!(arrowed(anchor, Placement::RIGHT), Some(px(10.)));
        assert_eq!(
            arrowed(rect(0., 200., 4., 20.), Placement::BOTTOM),
            Some(px(0.))
        );
        assert_eq!(
            arrowed(rect(398., 200., 2., 20.), Placement::BOTTOM),
            Some(px(50.))
        );
        assert_eq!(place(&input(anchor, Placement::BOTTOM)).arrow_offset, None);
    }

    #[test]
    fn an_anchor_scrolled_out_of_the_boundary_is_hidden() {
        let hidden = |anchor| place(&input(anchor, Placement::BOTTOM)).anchor_hidden;
        assert!(!hidden(rect(200., 200., 40., 20.)));
        assert!(
            !hidden(rect(-20., 200., 40., 20.)),
            "a half-visible anchor shows"
        );
        assert!(!hidden(rect(200., 200., 0., 0.)), "a point anchor shows");
        assert!(hidden(rect(-50., 200., 40., 20.)));
        assert!(hidden(rect(200., 420., 40., 20.)));
        assert!(hidden(rect(200., -30., 40., 20.)));
    }

    #[derive(Debug, Clone)]
    struct Case {
        anchor: (f32, f32, f32, f32),
        floating: (f32, f32),
        boundary: (f32, f32, f32, f32),
        pad: f32,
        gap: f32,
        shove: f32,
        placement: Placement,
        rtl: bool,
    }

    fn cases() -> impl proptest::strategy::Strategy<Value = Case> {
        use proptest::prelude::*;
        (
            (0f32..300., 0f32..300., 0f32..80., 0f32..80.),
            (1f32..400., 1f32..400.),
            (-50f32..50., -50f32..50., 100f32..600., 100f32..600.),
            0f32..20.,
            0f32..16.,
            -20f32..20.,
            proptest::sample::select(Placement::ALL.to_vec()),
            any::<bool>(),
        )
            .prop_map(
                |(anchor, floating, boundary, pad, gap, shove, placement, rtl)| Case {
                    anchor,
                    floating,
                    boundary,
                    pad,
                    gap,
                    shove,
                    placement,
                    rtl,
                },
            )
    }

    fn within(placed: Bounds<Pixels>, inner: Rect) -> bool {
        let at = Rect::of(placed);
        let slack = 0.01;
        at.x >= inner.x - slack
            && at.y >= inner.y - slack
            && at.right() <= inner.right() + slack
            && at.bottom() <= inner.bottom() + slack
    }

    fn setup(case: &Case, collision: Collision) -> Option<(PlaceInput, Rect)> {
        let (bx, by, bw, bh) = case.boundary;
        let boundary = rect(bx, by, bw, bh);
        let inner = Rect::of(boundary).inset(&collision.padding);
        let (ax, ay, aw, ah) = case.anchor;
        let anchor = Rect {
            x: inner.x + ax.min((inner.w - aw).max(0.)),
            y: inner.y + ay.min((inner.h - ah).max(0.)),
            w: aw.min(inner.w),
            h: ah.min(inner.h),
        };
        let input = PlaceInput {
            anchor: rect(anchor.x, anchor.y, anchor.w, anchor.h),
            floating: size(px(case.floating.0), px(case.floating.1)),
            boundary,
            placement: case.placement,
            side_offset: px(case.gap),
            align_offset: px(case.shove),
            collision,
            rtl: case.rtl,
            arrow: Some(px(8.)),
        };
        Some((input, inner))
    }

    proptest::proptest! {
        #[test]
        fn placed_bounds_stay_inside_the_padded_boundary_whenever_they_fit(case in cases()) {
            let collision = Collision {
                clamp_size: false,
                padding: Edges::all(px(case.pad)),
                ..Collision::default()
            };
            let (input, inner) = setup(&case, collision).unwrap();
            let anchor = Rect::of(input.anchor);
            let gap = case.gap;
            let room = |side: Side| match side {
                Side::Top => anchor.y - gap - inner.y,
                Side::Bottom => inner.bottom() - anchor.bottom() - gap,
                Side::Left => anchor.x - gap - inner.x,
                Side::Right => inner.right() - anchor.right() - gap,
            };
            let side = case.placement.side;
            let (main, cross, span) = match side.is_vertical() {
                true => (case.floating.1, case.floating.0, inner.w),
                false => (case.floating.0, case.floating.1, inner.h),
            };
            let fits = cross <= span && (room(side) >= main || room(side.opposite()) >= main);
            proptest::prop_assume!(fits);
            let placed = place(&input);
            proptest::prop_assert!(within(placed.bounds, inner), "{placed:?} outside {inner:?}");
        }

        #[test]
        fn clamped_bounds_stay_inside_the_padded_boundary_whenever_any_side_has_room(case in cases()) {
            let collision = Collision {
                padding: Edges::all(px(case.pad)),
                ..Collision::default()
            };
            let (input, inner) = setup(&case, collision).unwrap();
            let anchor = Rect::of(input.anchor);
            let gap = case.gap;
            let rooms = match case.placement.side.is_vertical() {
                true => [anchor.y - gap - inner.y, inner.bottom() - anchor.bottom() - gap],
                false => [anchor.x - gap - inner.x, inner.right() - anchor.right() - gap],
            };
            proptest::prop_assume!(rooms.iter().any(|room| *room >= 0.));
            let placed = place(&input);
            proptest::prop_assert!(within(placed.bounds, inner), "{placed:?} outside {inner:?}");
            proptest::prop_assert!(placed.bounds.size.width <= placed.available.width);
            proptest::prop_assert!(placed.bounds.size.height <= placed.available.height);
        }

        #[test]
        fn the_arrow_always_lands_on_the_surface(case in cases()) {
            let (input, _) = setup(&case, Collision::default()).unwrap();
            let placed = place(&input);
            let length = match placed.placement.side.is_vertical() {
                true => placed.bounds.size.width,
                false => placed.bounds.size.height,
            };
            let offset = placed.arrow_offset.unwrap();
            proptest::prop_assert!(offset >= px(0.));
            proptest::prop_assert!(offset <= (length - px(8.)).max(px(0.)));
        }

        #[test]
        fn a_flip_only_ever_picks_the_wanted_side_or_its_opposite(case in cases()) {
            let (input, _) = setup(&case, Collision::default()).unwrap();
            let side = place(&input).placement.side;
            let wanted = case.placement.side;
            proptest::prop_assert!(side == wanted || side == wanted.opposite());
        }
    }
}
