//! Center-preserving scaling for floating-point rectangles.

// Godot Crates
pub use godot::prelude::{Rect2, Vector2};

/// Rectangle transformations that preserve the center.
pub trait Rect2Ext {
    /// Returns a rectangle scaled around its existing center.
    ///
    /// The factor scales both dimensions equally.
    fn scale_and_reposition(&self, factor: f32) -> Rect2;
}

/// Scales a Godot rectangle's size and repositions it around its original center.
impl Rect2Ext for Rect2 {
    /// Returns a scaled rectangle with the original center.
    ///
    /// Returns the original rectangle for non-finite factors or factors less
    /// than `1.0e-6` away from `1.0`.
    ///
    /// Negative finite factors are treated as zero, producing zero size at
    /// the original center. Does not normalize negative rectangle dimensions.
    ///
    /// # Examples
    ///
    /// ```
    /// use godot::prelude::{Rect2, Vector2};
    /// use metazelda_rs::utils::rect2_ext::Rect2Ext;
    ///
    /// let rect = Rect2::new(Vector2::new(0.0, 0.0), Vector2::new(4.0, 2.0));
    /// let scaled = rect.scale_and_reposition(0.5);
    ///
    /// assert_eq!(scaled.size, Vector2::new(2.0, 1.0));
    /// assert_eq!(scaled.position, Vector2::new(1.0, 0.5));
    /// ```
    fn scale_and_reposition(&self, mut factor: f32) -> Rect2 {
        /// The strict tolerance within which a factor is treated as unchanged.
        const TOLERANCE: f32 = 1.0e-6;

        if !factor.is_finite() || (factor - 1.0).abs() < TOLERANCE {
            return *self;
        }

        if factor < 0.0 {
            factor = 0.0;
        }

        let new_size: Vector2 = self.size * factor;
        let center: Vector2 = self.center();
        let new_pos = center - new_size * 0.5;

        Rect2::new(new_pos, new_size)
    }
}
