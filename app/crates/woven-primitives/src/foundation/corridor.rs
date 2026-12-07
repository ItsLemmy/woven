use std::time::{Duration, Instant};

use gpui::{Bounds, Pixels, Point, point, px};

pub const SLACK: Pixels = px(6.);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    Inside,
    Corridor,
    Left,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HoverCorridor {
    apex: Point<Pixels>,
    target: Bounds<Pixels>,
    since: Instant,
    grace: Duration,
}

fn cross(o: Point<f32>, a: Point<f32>, b: Point<f32>) -> f32 {
    (a.x - o.x) * (b.y - o.y) - (a.y - o.y) * (b.x - o.x)
}

fn in_triangle(p: Point<f32>, a: Point<f32>, b: Point<f32>, c: Point<f32>) -> bool {
    let (d1, d2, d3) = (cross(a, b, p), cross(b, c, p), cross(c, a, p));
    let negative = d1 < 0. || d2 < 0. || d3 < 0.;
    let positive = d1 > 0. || d2 > 0. || d3 > 0.;
    !(negative && positive)
}

fn raw(at: Point<Pixels>) -> Point<f32> {
    point(at.x.as_f32(), at.y.as_f32())
}

impl HoverCorridor {
    pub fn new(apex: Point<Pixels>, target: Bounds<Pixels>, grace: Duration, now: Instant) -> Self {
        Self {
            apex,
            target,
            since: now,
            grace,
        }
    }

    pub fn apex(&self) -> Point<Pixels> {
        self.apex
    }

    pub fn target(&self) -> Bounds<Pixels> {
        self.target
    }

    pub fn retarget(&mut self, target: Bounds<Pixels>) {
        self.target = target;
    }

    fn near_edge(&self) -> (Point<f32>, Point<f32>) {
        let apex = raw(self.apex);
        let (left, top) = (self.target.left().as_f32(), self.target.top().as_f32());
        let (right, bottom) = (self.target.right().as_f32(), self.target.bottom().as_f32());
        let (a, b) = match apex {
            apex if apex.y >= bottom => (point(left, bottom), point(right, bottom)),
            apex if apex.y <= top => (point(left, top), point(right, top)),
            apex if apex.x <= left => (point(left, top), point(left, bottom)),
            _ => (point(right, top), point(right, bottom)),
        };
        let slack = SLACK.as_f32();
        let along = |from: Point<f32>, to: Point<f32>| {
            let (dx, dy) = (to.x - from.x, to.y - from.y);
            let length = (dx * dx + dy * dy).sqrt().max(1.);
            point(to.x + dx / length * slack, to.y + dy / length * slack)
        };
        (along(b, a), along(a, b))
    }

    pub fn holds(&self, at: Point<Pixels>, now: Instant) -> bool {
        if self.target.contains(&at) {
            return true;
        }
        let (a, b) = self.near_edge();
        now.saturating_duration_since(self.since) <= self.grace
            && in_triangle(raw(at), raw(self.apex), a, b)
    }

    pub fn track(&mut self, at: Point<Pixels>, now: Instant) -> Verdict {
        if self.target.contains(&at) {
            self.apex = at;
            self.since = now;
            return Verdict::Inside;
        }
        match self.holds(at, now) {
            true => {
                self.apex = at;
                self.since = now;
                Verdict::Corridor
            }
            false => Verdict::Left,
        }
    }
}

#[cfg(test)]
mod tests {
    use gpui::size;

    use super::*;

    const GRACE: Duration = Duration::from_millis(400);

    fn rect(x: f32, y: f32, w: f32, h: f32) -> Bounds<Pixels> {
        Bounds::new(point(px(x), px(y)), size(px(w), px(h)))
    }

    fn pt(x: f32, y: f32) -> Point<Pixels> {
        point(px(x), px(y))
    }

    fn tray() -> Bounds<Pixels> {
        rect(18., 400., 264., 220.)
    }

    fn footer_icon() -> Point<Pixels> {
        pt(40., 660.)
    }

    fn ms(millis: u64) -> Duration {
        Duration::from_millis(millis)
    }

    fn corridor(now: Instant) -> HoverCorridor {
        HoverCorridor::new(footer_icon(), tray(), GRACE, now)
    }

    #[test]
    fn a_point_in_the_tray_is_inside_whatever_the_time() {
        let start = Instant::now();
        assert!(corridor(start).holds(pt(270., 410.), start + Duration::from_secs(60)));
    }

    #[test]
    fn a_diagonal_from_the_footer_icon_to_the_trays_top_right_stays_locked() {
        let start = Instant::now();
        let mut corridor = corridor(start);
        let goal = pt(tray().right().as_f32() - 4., tray().top().as_f32() + 4.);
        let from = footer_icon();
        let mut verdicts = Vec::new();
        for step in 1..=20 {
            let t = step as f32 / 20.;
            let at = pt(
                from.x.as_f32() + (goal.x.as_f32() - from.x.as_f32()) * t,
                from.y.as_f32() + (goal.y.as_f32() - from.y.as_f32()) * t,
            );
            verdicts.push(corridor.track(at, start + ms(step * 12)));
        }
        assert!(
            !verdicts.contains(&Verdict::Left),
            "the diagonal slipped out: {verdicts:?}"
        );
        assert_eq!(verdicts.last(), Some(&Verdict::Inside));
        assert!(verdicts.contains(&Verdict::Corridor));
    }

    #[test]
    fn sliding_sideways_along_the_footer_leaves_the_corridor() {
        let start = Instant::now();
        assert_eq!(
            corridor(start).track(pt(120., 664.), start + ms(10)),
            Verdict::Left,
            "moving onto the next footer icon is a real move"
        );
    }

    #[test]
    fn heading_down_and_away_leaves_the_corridor() {
        let start = Instant::now();
        assert_eq!(
            corridor(start).track(pt(42., 690.), start + ms(10)),
            Verdict::Left
        );
    }

    #[test]
    fn a_pointer_that_dawdles_in_the_corridor_loses_it() {
        let start = Instant::now();
        let mut corridor = corridor(start);
        assert_eq!(
            corridor.track(pt(80., 630.), start + ms(50)),
            Verdict::Corridor
        );
        assert_eq!(
            corridor.track(pt(100., 625.), start + ms(50) + GRACE + ms(1)),
            Verdict::Left
        );
    }

    #[test]
    fn the_corridor_narrows_as_the_apex_follows_the_pointer() {
        let start = Instant::now();
        let mut corridor = corridor(start);
        let near = pt(150., 625.);
        assert_eq!(corridor.track(near, start + ms(10)), Verdict::Corridor);
        assert_eq!(corridor.apex(), near);
        assert!(
            !corridor.holds(pt(30., 640.), start + ms(20)),
            "a step back toward the first icon left the narrowed corridor"
        );
    }

    #[test]
    fn the_corridor_works_toward_a_target_on_any_side() {
        let start = Instant::now();
        let target = rect(300., 100., 200., 300.);
        let right = HoverCorridor::new(pt(250., 120.), target, GRACE, start);
        assert!(right.holds(pt(280., 200.), start));
        assert!(!right.holds(pt(240., 400.), start));
        let left = HoverCorridor::new(pt(560., 200.), target, GRACE, start);
        assert!(left.holds(pt(520., 220.), start));
        assert!(!left.holds(pt(560., 450.), start));
        let below = HoverCorridor::new(pt(400., 60.), target, GRACE, start);
        assert!(below.holds(pt(400., 90.), start));
        assert!(!below.holds(pt(200., 60.), start));
    }

    #[test]
    fn entering_the_target_restarts_the_grace_from_there() {
        let start = Instant::now();
        let mut corridor = corridor(start);
        let inside = pt(100., 500.);
        assert_eq!(corridor.track(inside, start + ms(1000)), Verdict::Inside);
        assert_eq!(corridor.apex(), inside);
        assert_eq!(corridor.target(), tray());
    }

    #[test]
    fn a_retargeted_corridor_aims_at_the_new_bounds() {
        let start = Instant::now();
        let mut corridor = corridor(start);
        corridor.retarget(rect(400., 600., 100., 100.));
        assert!(corridor.holds(pt(420., 650.), start));
        assert!(!corridor.holds(pt(100., 500.), start));
    }
}
