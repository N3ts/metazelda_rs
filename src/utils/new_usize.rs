// External Crates
use indexmap::IndexMap;

pub trait NewUsize {
    fn new_usize(&self) -> usize;
}

impl<V> NewUsize for IndexMap<usize, V> {
    fn new_usize(&self) -> usize {
        let mut key: usize = self.len();

        while self.get(&key).is_some() {
            key += 1;
        }

        key
    }
}
