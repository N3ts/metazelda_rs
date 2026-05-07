// Godot Crates
pub use godot::prelude::{Rect2, Vector2};

pub trait Rect2Ext {
    fn scale_and_reposition(&self, factor: f32) -> Rect2;
}

impl Rect2Ext for Rect2 {
    fn scale_and_reposition(&self, mut factor: f32) -> Rect2 {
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
