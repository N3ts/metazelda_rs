//! Sequential ID allocation using a mutable next-value state.
//!
//! [`IdDispenser`](crate::utils::id_handling::IdDispenser) delegates advancement
//! to [`IncrementId`](crate::utils::id_handling::IncrementId).
//! The supplied unsigned integer implementations use saturating arithmetic.

// Standard Libraries
use std::hash::Hash;

/// An ID value that can return its current value and advance its state.
///
/// Implementations define advancement and exhaustion behavior.
/// Callers must not assume that returned values remain unique indefinitely.
pub trait IncrementId: Copy + Clone + Eq + Hash + Default {
    /// Returns the current ID and prepares the next value.
    fn next(&mut self) -> Self;
}

/// Returns the current value and increments it with saturation.
///
/// Once `u32::MAX` is reached, subsequent calls repeatedly return that value.
impl IncrementId for u32 {
    fn next(&mut self) -> Self {
        let current = *self;
        *self = self.saturating_add(1);

        current
    }
}

/// Returns the current value and increments it with saturation.
///
/// Once `u64::MAX` is reached, subsequent calls repeatedly return that value.
impl IncrementId for u64 {
    fn next(&mut self) -> Self {
        let current = *self;
        *self = self.saturating_add(1);

        current
    }
}

/// Returns the current value and increments it with saturation.
///
/// Once `usize::MAX` is reached, subsequent calls repeatedly return that value.
impl IncrementId for usize {
    fn next(&mut self) -> Self {
        let current = *self;
        *self = self.saturating_add(1);

        current
    }
}

/// Dispenses IDs by advancing a stored value.
///
/// Default construction starts at `Id::default()`. For the provided unsigned
/// integer implementations, that is zero.
///
/// Uniqueness depends on [`IncrementId`]. The provided implementations repeat
/// their maximum value after saturation.
///
/// # Examples
///
/// ```
/// use metazelda_rs::utils::id_handling::IdDispenser;
///
/// let mut ids = IdDispenser::<usize>::new_from(10);
/// assert_eq!(ids.next_id(), 10);
/// assert_eq!(ids.next_id(), 11);
/// ```
#[derive(Default)]
pub struct IdDispenser<Id>
where
    Id: IncrementId,
{
    /// The value returned and advanced by the next allocation.
    current: Id,
}

impl<Id: IncrementId> IdDispenser<Id>
where
    Id: IncrementId,
{
    /// Returns the current ID and advances the stored state.
    ///
    /// Delegates advancement and exhaustion behavior to [`IncrementId::next`].
    pub fn next_id(&mut self) -> Id {
        self.current.next()
    }

    /// Creates a dispenser whose first returned ID is `start_value`.
    pub fn new_from(start_value: Id) -> Self {
        Self {
            current: start_value,
        }
    }
}
