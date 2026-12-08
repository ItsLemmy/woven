use gpui::{Bounds, Pixels, Size, point, px};
pub fn outside(viewport: Size<Pixels>, pages: &[Bounds<Pixels>]) -> Option<Vec<Bounds<Pixels>>> {
    let whole = Bounds::new(point(px(0.), px(0.)), viewport);
    let pages: Vec<Bounds<Pixels>> = pages
        .iter()
        .map(|page| page.intersect(&whole))
        .filter(|page| page.size.width > px(0.) && page.size.height > px(0.))
        .collect();
    if pages.is_empty() {
        return None;
    }
    let mut left = vec![whole];
    for page in &pages {
        left = left.into_iter().flat_map(|area| cut(area, page)).collect();
    }
    Some(left)
}
fn cut(area: Bounds<Pixels>, hole: &Bounds<Pixels>) -> Vec<Bounds<Pixels>> {
    let inside = area.intersect(hole);
    if inside.size.width <= px(0.) || inside.size.height <= px(0.) {
        return vec![area];
    }
    let mut parts = Vec::with_capacity(4);
    let mut strip = |left, top, right, bottom| {
        if right > left && bottom > top {
            parts.push(Bounds::from_corners(point(left, top), point(right, bottom)));
        }
    };
    strip(area.left(), area.top(), area.right(), inside.top());
    strip(area.left(), inside.bottom(), area.right(), area.bottom());
    strip(area.left(), inside.top(), inside.left(), inside.bottom());
    strip(inside.right(), inside.top(), area.right(), inside.bottom());
    parts
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::size;

    fn rect(x: f32, y: f32, width: f32, height: f32) -> Bounds<Pixels> {
        Bounds::new(point(px(x), px(y)), size(px(width), px(height)))
    }

    fn area(parts: &[Bounds<Pixels>]) -> f32 {
        parts
            .iter()
            .map(|part| f32::from(part.size.width) * f32::from(part.size.height))
            .sum()
    }

    fn takes(parts: &[Bounds<Pixels>], x: f32, y: f32) -> bool {
        parts.iter().any(|part| part.contains(&point(px(x), px(y))))
    }

    #[test]
    fn no_page_leaves_the_pointer_to_gpui_all_over() {
        assert_eq!(outside(size(px(800.), px(600.)), &[]), None);
    }

    #[test]
    fn a_page_off_the_window_or_empty_leaves_it_all_over() {
        let viewport = size(px(800.), px(600.));
        assert_eq!(
            outside(
                viewport,
                &[rect(900., 0., 50., 50.), rect(10., 10., 0., 40.)]
            ),
            None
        );
    }

    #[test]
    fn a_page_is_cut_out_and_the_rest_stays() {
        let parts = outside(size(px(800.), px(600.)), &[rect(228., 8., 564., 584.)]).unwrap();
        assert_eq!(area(&parts), 800. * 600. - 564. * 584.);
        assert!(takes(&parts, 100., 300.), "the sidebar");
        assert!(takes(&parts, 400., 4.), "above the page");
        assert!(takes(&parts, 796., 300.), "right of the page");
        assert!(!takes(&parts, 400., 300.), "the page");
        assert!(!takes(&parts, 228., 8.), "the page's corner");
    }

    #[test]
    fn a_split_keeps_the_gap_between_panes_for_gpui() {
        let panes = [rect(228., 8., 400., 584.), rect(636., 8., 156., 584.)];
        let parts = outside(size(px(800.), px(600.)), &panes).unwrap();
        assert!(takes(&parts, 632., 300.), "the gap's handle");
        assert!(!takes(&parts, 300., 300.));
        assert!(!takes(&parts, 700., 300.));
        assert_eq!(area(&parts), 800. * 600. - 400. * 584. - 156. * 584.);
    }

    #[test]
    fn overlapping_pages_are_cut_once() {
        let pages = [rect(100., 100., 300., 300.), rect(200., 200., 300., 300.)];
        let parts = outside(size(px(800.), px(600.)), &pages).unwrap();
        assert_eq!(area(&parts), 800. * 600. - (300. * 300. * 2. - 200. * 200.));
    }

    #[test]
    fn a_page_over_the_whole_window_leaves_nothing_for_gpui() {
        let parts = outside(size(px(800.), px(600.)), &[rect(0., 0., 800., 600.)]).unwrap();
        assert!(parts.is_empty());
    }

    #[test]
    fn a_page_past_the_edge_is_cut_to_the_window() {
        let parts = outside(size(px(800.), px(600.)), &[rect(700., 500., 300., 300.)]).unwrap();
        assert_eq!(area(&parts), 800. * 600. - 100. * 100.);
    }
}
