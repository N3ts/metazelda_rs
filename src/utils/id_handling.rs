// Standar Libraries
use std::hash::Hash;

/// Trait necessary for incrementing and dispensing Ids automatically.
pub trait IncrementId: Copy + Clone + Eq + Hash + Default {
    /// Calculates and returns the current ID,
    /// then prepares the next one in the sequence.
    fn next(&mut self) -> Self;
}

impl IncrementId for u32 {
    fn next(&mut self) -> Self {
        let current = *self;
        *self = self.saturating_add(1);

        current
    }
}

impl IncrementId for u64 {
    fn next(&mut self) -> Self {
        let current = *self;
        *self = self.saturating_add(1);

        current
    }
}

impl IncrementId for usize {
    fn next(&mut self) -> Self {
        let current = *self;
        *self = self.saturating_add(1);

        current
    }
}

/// Manages and dispenses the next Node ID
#[derive(Default)]
pub struct IdDispenser<Id>
where
    Id: IncrementId,
{
    current: Id,
}

impl<Id: IncrementId> IdDispenser<Id>
where
    Id: IncrementId,
{
    // Calculates and returns the next Node ID
    pub fn next_id(&mut self) -> Id {
        self.current.next()
    }

    pub fn new_from(start_value: Id) -> Self {
        Self {
            current: start_value,
        }
    }
}
