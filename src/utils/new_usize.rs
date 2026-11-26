//! Selection of unused `usize` keys without reserving them.

// External Crates
use indexmap::IndexMap;

/// Finds an unused integer key.
pub trait NewUsize {
    /// Returns an unused key without inserting or reserving it.
    ///
    /// Repeated calls may return the same value if the collection is unchanged.
    fn new_usize(&self) -> usize;
}

/// Searches for an unused key starting at the map's entry count.
///
/// Returns the first unused key at or above `self.len()`.
/// Gaps below that starting point are not considered.
///
/// # Examples
///
/// ```
/// use indexmap::IndexMap;
/// use metazelda_rs::utils::new_usize::NewUsize;
///
/// let mut map = IndexMap::new();
/// map.insert(0, "first");
/// map.insert(2, "third");
///
/// assert_eq!(map.new_usize(), 3);
/// assert_eq!(map.len(), 2);
/// ```
impl<V> NewUsize for IndexMap<usize, V> {
    fn new_usize(&self) -> usize {
        let mut key: usize = self.len();

        while self.get(&key).is_some() {
            key += 1;
        }

        key
    }
}
