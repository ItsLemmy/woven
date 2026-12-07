#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pt {
    pub x: f32,
    pub y: f32,
}

impl Pt {
    pub fn new(x: f32, y: f32) -> Self {
        Pt { x, y }
    }
}

impl Rect {
    pub fn contains(&self, point: Pt) -> bool {
        (self.x..=self.right()).contains(&point.x) && (self.y..=self.bottom()).contains(&point.y)
    }

    pub fn holds(&self, inner: Rect) -> bool {
        self.x <= inner.x
            && self.y <= inner.y
            && inner.right() <= self.right()
            && inner.bottom() <= self.bottom()
    }

    pub fn right(&self) -> f32 {
        self.x + self.width
    }

    pub fn bottom(&self) -> f32 {
        self.y + self.height
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Surface {
    pub rect: Rect,
    pub radius: f32,
}

pub fn rail(width: f32, viewport_height: f32) -> Surface {
    Surface {
        rect: Rect {
            x: 0.,
            y: 0.,
            width: width.max(0.),
            height: viewport_height.max(0.),
        },
        radius: 0.,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_rail_is_flush_at_the_top_left_with_square_corners() {
        let rail = rail(48., 900.);
        assert_eq!(
            rail.rect,
            Rect {
                x: 0.,
                y: 0.,
                width: 48.,
                height: 900.
            }
        );
        assert_eq!(rail.radius, 0.);
        assert!(rail.rect.contains(Pt::new(47., 899.)));
        assert!(!rail.rect.contains(Pt::new(49., 10.)));
    }
}
