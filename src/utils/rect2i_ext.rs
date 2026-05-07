// Standard Libraries
use std::cmp::{max, min};

// Godot Libraries
pub use godot::prelude::{Rect2, Rect2i, Vector2, Vector2i, godot_print};

pub trait Rect2iExt {
    fn from_extremes(x: i32, y: i32, right: i32, bottom: i32) -> Self;
    fn from_extremes_vec(min: Vector2i, max: Vector2i) -> Self;
    fn from_extremes_inclusive(min: Vector2i, max: Vector2i) -> Self;
    fn bounding_box(points: impl Iterator<Item = Vector2i>) -> Self;

    fn left(&self) -> i32;
    fn top(&self) -> i32;
    fn width(&self) -> i32;
    fn height(&self) -> i32;
    fn bottom(&self) -> i32;
    fn right(&self) -> i32;
    fn top_left(&self) -> Vector2i;
    fn top_right(&self) -> Vector2i;
    fn bottom_left(&self) -> Vector2i;
    fn bottom_right(&self) -> Vector2i;
    fn midpoint(&self) -> Vector2;
    fn center(&self) -> Vector2;

    fn min(&self) -> Vector2i;
    fn max(&self) -> Vector2i;
    fn half_size(&self) -> Vector2;
    fn contains_point(&self, x: i32, y: i32) -> bool;
    fn contains_point_vector(&self, pos: Vector2i) -> bool;
    fn overlaps(&self, other: &Self) -> bool;

    fn grow(&self, dx: i32, dy: i32) -> Self;
    fn translate(&self, dx: i32, dy: i32) -> Self;
    fn union(&self, other: &Self) -> Self;
    fn intersect(&self, other: &Self) -> Self;
    fn scale_i32(&self, factor: i32) -> Self;
    fn scale_f32(&self, factor: f32) -> Rect2;
    fn scale_xy(&self, factor_x: f32, factor_y: f32) -> Rect2;
}

impl Rect2iExt for Rect2i {
    fn from_extremes(x: i32, y: i32, right: i32, bottom: i32) -> Self {
        Rect2i {
            position: Vector2i::new(x, y),
            size: Vector2i::new(right.wrapping_sub(x), bottom.wrapping_sub(y)),
        }
    }

    fn from_extremes_vec(min: Vector2i, max: Vector2i) -> Self {
        Self::from_extremes(min.x, min.y, max.x, max.y)
    }

    fn from_extremes_inclusive(min: Vector2i, max: Vector2i) -> Self {
        Self::from_extremes_vec(min, max + Vector2i::new(1, 1))
    }

    fn bounding_box(points: impl Iterator<Item = Vector2i>) -> Self {
        let mut min_x = i32::MAX;
        let mut min_y = i32::MAX;
        let mut max_x = i32::MIN;
        let mut max_y = i32::MIN;

        for p in points {
            min_x = min(min_x, p.x);
            max_x = max(max_x, p.x);
            min_y = min(min_y, p.y);
            max_y = max(max_y, p.y);
        }

        if min_x > max_x || min_y > max_y {
            return Rect2i::new(Vector2i::new(0, 0), Vector2i::new(0, 0));
        }

        Self::from_extremes(min_x, min_y, max_x + 1, max_y + 1)
    }

    fn left(&self) -> i32 {
        self.position.x
    }

    fn top(&self) -> i32 {
        self.position.y
    }

    fn width(&self) -> i32 {
        self.size.x
    }

    fn height(&self) -> i32 {
        self.size.y
    }

    fn bottom(&self) -> i32 {
        self.position.y.wrapping_add(self.size.y)
    }

    fn right(&self) -> i32 {
        self.position.x.wrapping_add(self.size.x)
    }

    fn top_left(&self) -> Vector2i {
        self.position
    }

    fn top_right(&self) -> Vector2i {
        Vector2i::new(self.right(), self.position.y)
    }

    fn bottom_left(&self) -> Vector2i {
        Vector2i::new(self.position.x, self.bottom())
    }

    fn bottom_right(&self) -> Vector2i {
        self.position + self.size
    }

    fn midpoint(&self) -> Vector2 {
        Vector2::new(
            self.position.x as f32 + self.size.x as f32 / 2.0,
            self.position.y as f32 + self.size.y as f32 / 2.0,
        )
    }

    fn center(&self) -> Vector2 {
        self.midpoint()
    }

    fn min(&self) -> Vector2i {
        self.top_left()
    }

    fn max(&self) -> Vector2i {
        self.bottom_right()
    }

    fn half_size(&self) -> Vector2 {
        Vector2::new(self.size.x as f32 / 2.0, self.size.y as f32 / 2.0)
    }

    fn contains_point(&self, x: i32, y: i32) -> bool {
        x >= self.position.x && x < self.right() && y >= self.position.y && y < self.bottom()
    }

    fn contains_point_vector(&self, pos: Vector2i) -> bool {
        self.contains_point(pos.x, pos.y)
    }

    fn overlaps(&self, other: &Self) -> bool {
        let mid = self.midpoint();
        let omid = other.midpoint();
        let half = self.half_size();
        let ohalf = other.half_size();

        (mid.x - omid.x).abs() < half.x + ohalf.x && (mid.y - omid.y).abs() < half.y + ohalf.y
    }

    fn grow(&self, dx: i32, dy: i32) -> Self {
        Rect2i {
            position: Vector2i::new(self.position.x - dx, self.position.y - dy),
            size: Vector2i::new(self.size.x + 2 * dx, self.size.y + 2 * dy),
        }
    }

    fn translate(&self, dx: i32, dy: i32) -> Self {
        Rect2i {
            position: Vector2i::new(self.position.x + dx, self.position.y + dy),
            size: self.size,
        }
    }

    fn union(&self, other: &Self) -> Self {
        Self::from_extremes(
            min(self.position.x, other.position.x),
            min(self.position.y, other.position.y),
            max(self.right(), other.right()),
            max(self.bottom(), other.bottom()),
        )
    }

    fn intersect(&self, other: &Self) -> Self {
        let left = max(self.position.x, other.position.x);
        let top = max(self.position.y, other.position.y);
        let right = min(self.right(), other.right());
        let bottom = min(self.bottom(), other.bottom());

        let width = right - left;
        let height = bottom - top;

        if width <= 0 || height <= 0 {
            return Rect2i::new(Vector2i::new(0, 0), Vector2i::new(0, 0));
        }

        Rect2i::new(Vector2i::new(left, top), Vector2i::new(width, height))
    }

    fn scale_i32(&self, factor: i32) -> Self {
        Rect2i {
            position: self.position * factor,
            size: self.size * factor,
        }
    }

    fn scale_f32(&self, factor: f32) -> Rect2 {
        Rect2 {
            position: Vector2::new(
                self.position.x as f32 * factor,
                self.position.y as f32 * factor,
            ),
            size: Vector2::new(self.size.x as f32 * factor, self.size.y as f32 * factor),
        }
    }

    fn scale_xy(&self, factor_x: f32, factor_y: f32) -> Rect2 {
        Rect2 {
            position: Vector2::new(
                self.position.x as f32 * factor_x,
                self.position.y as f32 * factor_y,
            ),
            size: Vector2::new(self.size.x as f32 * factor_x, self.size.y as f32 * factor_y),
        }
    }
}
