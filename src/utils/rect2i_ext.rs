//! Integer rectangle construction, measurements, and transformations.
//!
//! Normalized rectangles include their left and top boundaries and exclude
//! their right and bottom boundaries. Inclusive constructors interpret
//! coordinates as occupied grid cells.

// Standard Libraries
use std::cmp::{max, min};

// Godot Libraries
pub use godot::prelude::{godot_print, Rect2, Rect2i, Vector2, Vector2i};

/// Construction, measurement, and transformation operations for integer rectangles.
pub trait Rect2iExt {
    /// Constructs a rectangle from left, top, right, and bottom boundaries.
    fn from_extremes(x: i32, y: i32, right: i32, bottom: i32) -> Self;

    /// Constructs a rectangle from minimum and exclusive maximum coordinates.
    fn from_extremes_vec(min: Vector2i, max: Vector2i) -> Self;

    /// Constructs a rectangle enclosing both endpoint grid cells.
    fn from_extremes_inclusive(min: Vector2i, max: Vector2i) -> Self;

    /// Returns a rectangle enclosing every supplied grid cell.
    fn bounding_box(points: impl Iterator<Item = Vector2i>) -> Self;

    /// Returns the left boundary.
    fn left(&self) -> i32;

    /// Returns the top boundary.
    fn top(&self) -> i32;

    /// Returns the horizontal size.
    fn width(&self) -> i32;

    /// Returns the vertical size.
    fn height(&self) -> i32;

    /// Returns the exclusive bottom boundary.
    fn bottom(&self) -> i32;

    /// Returns the exclusive right boundary.
    fn right(&self) -> i32;

    /// Returns the top-left boundary corner.
    fn top_left(&self) -> Vector2i;

    /// Returns the corner at the exclusive right and top boundaries.
    fn top_right(&self) -> Vector2i;

    /// Returns the corner at the left and exclusive bottom boundaries.
    fn bottom_left(&self) -> Vector2i;

    /// Returns the exclusive bottom-right boundary corner.
    fn bottom_right(&self) -> Vector2i;

    /// Returns the geometric midpoint with fractional coordinates.
    fn midpoint(&self) -> Vector2;

    /// Returns the geometric center with fractional coordinates.
    fn center(&self) -> Vector2;

    /// Returns the top-left boundary corner.
    fn min(&self) -> Vector2i;

    /// Returns the exclusive bottom-right boundary corner.
    fn max(&self) -> Vector2i;

    /// Returns half the size with fractional components.
    fn half_size(&self) -> Vector2;

    /// Returns whether the point lies within the rectangle.
    fn contains_point(&self, x: i32, y: i32) -> bool;

    /// Returns whether the position lies within the rectangle.
    fn contains_point_vector(&self, pos: Vector2i) -> bool;

    /// Returns whether the rectangles overlap along both axes.
    fn overlaps(&self, other: &Self) -> bool;

    /// Expands each horizontal side by delta x `dx` and each vertical side by delta y `dy`.
    fn grow(&self, dx: i32, dy: i32) -> Self;

    /// Translates the position by `(dx, dy)` without changing size.
    fn translate(&self, dx: i32, dy: i32) -> Self;

    /// Returns a rectangle enclosing both rectangles.
    fn union(&self, other: &Self) -> Self;

    /// Returns their positive-area intersection.
    fn intersect(&self, other: &Self) -> Self;

    /// Scales position and size by an integer factor around the origin.
    fn scale_i32(&self, factor: i32) -> Self;

    /// Scales position and size around the origin, returning a floating-point rectangle.
    fn scale_f32(&self, factor: f32) -> Rect2;

    /// Scales position and size independently along each axis around the origin.
    fn scale_xy(&self, factor_x: f32, factor_y: f32) -> Rect2;
}

/// Implements rectangle operations for Godot's integer rectangle type.
///
/// Boundary and containment operations assume nonnegative dimensions.
/// Transformations return new rectangles without modifying their inputs.
///
/// Does not normalize negative sizes or validate scaling factors.
/// Floating-point conversions can lose precision for large coordinates.
///
/// # Arithmetic
///
/// Boundary subtraction in `from_extremes` and boundary addition in
/// `right` and `bottom` use wrapping arithmetic. Other integer calculations
/// can panic on overflow when checks are enabled.
///
/// # Examples
///
/// ```
/// use godot::prelude::{Rect2i, Vector2i};
/// use metazelda_rs::utils::rect2i_ext::Rect2iExt;
///
/// let rect = Rect2i::from_extremes_inclusive(
///     Vector2i::new(1, 2),
///     Vector2i::new(3, 4),
/// );
///
/// assert_eq!(rect.size, Vector2i::new(3, 3));
/// assert!(Rect2iExt::contains_point(&rect, 3, 4));
/// assert!(!Rect2iExt::contains_point(&rect, 4, 4));
/// ```
impl Rect2iExt for Rect2i {
    /// Constructs a rectangle from left, top, right, and bottom boundaries.
    ///
    /// Right and bottom are exclusive. Reversed boundaries are not reordered.
    ///
    /// Computes size using wrapping subtraction without reordering boundaries.
    fn from_extremes(x: i32, y: i32, right: i32, bottom: i32) -> Self {
        Rect2i {
            position: Vector2i::new(x, y),
            size: Vector2i::new(right.wrapping_sub(x), bottom.wrapping_sub(y)),
        }
    }

    /// Constructs a rectangle from minimum and exclusive maximum coordinates.
    ///
    /// Delegates to [`Self::from_extremes`] using the supplied vector components.
    fn from_extremes_vec(min: Vector2i, max: Vector2i) -> Self {
        Self::from_extremes(min.x, min.y, max.x, max.y)
    }

    /// Constructs a rectangle enclosing both endpoint grid cells.
    ///
    /// Adds one to each component of the maximum coordinate to obtain
    /// exclusive right and bottom boundaries.
    ///
    /// Increments the inclusive maximum before constructing exclusive boundaries.
    ///
    /// Requires `min.x <= max.x` and `min.y <= max.y`.
    /// Reversed endpoints are not reordered.
    ///
    /// # Panics
    ///
    /// Maximum-coordinate arithmetic can panic on overflow when checks are enabled.
    fn from_extremes_inclusive(min: Vector2i, max: Vector2i) -> Self {
        Self::from_extremes_vec(min, max + Vector2i::new(1, 1))
    }

    /// Returns a rectangle enclosing every supplied grid cell.
    ///
    /// Returns an empty rectangle at the origin for an empty iterator.
    ///
    /// Finds coordinate extrema and includes the full extent of each grid cell.
    ///
    /// # Panics
    ///
    /// Adding one to a maximum coordinate can panic on overflow when checks
    /// are enabled.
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

    /// Returns the left boundary.
    fn left(&self) -> i32 {
        self.position.x
    }

    /// Returns the top boundary.
    fn top(&self) -> i32 {
        self.position.y
    }

    /// Returns the horizontal size.
    fn width(&self) -> i32 {
        self.size.x
    }

    /// Returns the vertical size.
    fn height(&self) -> i32 {
        self.size.y
    }

    /// Returns the exclusive bottom boundary.
    ///
    /// Adds vertical position and height using wrapping arithmetic.
    fn bottom(&self) -> i32 {
        self.position.y.wrapping_add(self.size.y)
    }

    /// Returns the exclusive right boundary.
    ///
    /// Adds horizontal position and width using wrapping arithmetic.
    fn right(&self) -> i32 {
        self.position.x.wrapping_add(self.size.x)
    }

    /// Returns the top-left boundary corner.
    fn top_left(&self) -> Vector2i {
        self.position
    }

    /// Returns the corner at the exclusive right and top boundaries.
    fn top_right(&self) -> Vector2i {
        Vector2i::new(self.right(), self.position.y)
    }

    /// Returns the corner at the left and exclusive bottom boundaries.
    fn bottom_left(&self) -> Vector2i {
        Vector2i::new(self.position.x, self.bottom())
    }

    /// Returns the exclusive bottom-right boundary corner.
    ///
    /// Returns position plus size using vector addition.
    ///
    /// Unlike [`Self::right`] and [`Self::bottom`], this does not explicitly
    /// request wrapping arithmetic.
    fn bottom_right(&self) -> Vector2i {
        self.position + self.size
    }

    /// Returns the geometric midpoint with fractional coordinates.
    fn midpoint(&self) -> Vector2 {
        Vector2::new(
            self.position.x as f32 + self.size.x as f32 / 2.0,
            self.position.y as f32 + self.size.y as f32 / 2.0,
        )
    }

    /// Returns the geometric center with fractional coordinates.
    ///
    /// Returns [`Self::midpoint`].
    fn center(&self) -> Vector2 {
        self.midpoint()
    }

    /// Returns the top-left boundary corner.
    ///
    /// Returns [`Self::top_left`] without normalizing the rectangle.
    fn min(&self) -> Vector2i {
        self.top_left()
    }

    /// Returns the exclusive bottom-right boundary corner.
    ///
    /// Returns [`Self::bottom_right`] without normalizing the rectangle.
    fn max(&self) -> Vector2i {
        self.bottom_right()
    }

    /// Returns half the size with fractional components.
    fn half_size(&self) -> Vector2 {
        Vector2::new(self.size.x as f32 / 2.0, self.size.y as f32 / 2.0)
    }

    /// Returns whether the point lies within the rectangle.
    ///
    /// Includes left and top boundaries; excludes right and bottom.
    fn contains_point(&self, x: i32, y: i32) -> bool {
        x >= self.position.x && x < self.right() && y >= self.position.y && y < self.bottom()
    }

    /// Returns whether the position lies within the rectangle.
    ///
    /// Uses the same boundaries as [`Self::contains_point`].
    fn contains_point_vector(&self, pos: Vector2i) -> bool {
        self.contains_point(pos.x, pos.y)
    }

    /// Returns whether the rectangles overlap along both axes.
    ///
    /// Touching boundaries alone do not count as overlap.
    ///
    /// Compares floating-point center separation against summed half-sizes.
    ///
    /// Uses strict comparisons on both axes. Large coordinates can lose precision.
    /// Degenerate rectangles are not explicitly excluded and may pass this test
    /// when positioned inside another rectangle.
    fn overlaps(&self, other: &Self) -> bool {
        let mid = self.midpoint();
        let omid = other.midpoint();
        let half = self.half_size();
        let ohalf = other.half_size();

        (mid.x - omid.x).abs() < half.x + ohalf.x && (mid.y - omid.y).abs() < half.y + ohalf.y
    }

    /// Expands each horizontal side by delta x `dx` and each vertical
    /// side by delta y `dy`.
    ///
    /// Negative values shrink the rectangle. The center is preserved.
    fn grow(&self, dx: i32, dy: i32) -> Self {
        Rect2i {
            position: Vector2i::new(self.position.x - dx, self.position.y - dy),
            size: Vector2i::new(self.size.x + 2 * dx, self.size.y + 2 * dy),
        }
    }

    /// Translates the position by `(dx, dy)` without changing size.
    fn translate(&self, dx: i32, dy: i32) -> Self {
        Rect2i {
            position: Vector2i::new(self.position.x + dx, self.position.y + dy),
            size: self.size,
        }
    }

    /// Returns a rectangle enclosing both rectangles.
    ///
    /// Computes the smallest enclosing boundaries without treating empty
    /// rectangles specially.
    fn union(&self, other: &Self) -> Self {
        Self::from_extremes(
            min(self.position.x, other.position.x),
            min(self.position.y, other.position.y),
            max(self.right(), other.right()),
            max(self.bottom(), other.bottom()),
        )
    }

    /// Returns their positive-area intersection.
    ///
    /// Returns an empty rectangle at the origin when no positive-area
    /// intersection exists.
    ///
    /// Computes intersecting boundaries and returns an empty rectangle at the
    /// origin if either resulting dimension is nonpositive.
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

    /// Scales position and size by an integer factor around the origin.
    ///
    /// Multiplies both position and size without clamping the factor.
    ///
    /// Negative factors can produce negative dimensions.
    fn scale_i32(&self, factor: i32) -> Self {
        Rect2i {
            position: self.position * factor,
            size: self.size * factor,
        }
    }

    /// Scales position and size around the origin, returning a floating-point rectangle.
    ///
    /// Converts components to floating point and scales position and size.
    ///
    /// Does not reject negative or non-finite factors.
    fn scale_f32(&self, factor: f32) -> Rect2 {
        Rect2 {
            position: Vector2::new(
                self.position.x as f32 * factor,
                self.position.y as f32 * factor,
            ),
            size: Vector2::new(self.size.x as f32 * factor, self.size.y as f32 * factor),
        }
    }

    /// Scales position and size independently along each axis around the origin.
    ///
    /// Converts components to floating point and scales each axis separately.
    ///
    /// Does not reject negative or non-finite factors.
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
