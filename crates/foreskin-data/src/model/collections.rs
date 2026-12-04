//! Insertion-ordered set and string map, standing in for the C# `HashSet` / `Dictionary`
//! whose enumeration order (insertion order) shows up in lists and solver input.

use std::collections::{HashMap, HashSet};
use std::hash::Hash;

/// Set of ids that iterates in insertion order.
#[derive(Debug, Clone)]
pub struct IdSet<T> {
    items: Vec<T>,
    index: HashSet<T>,
}

impl<T> Default for IdSet<T> {
    fn default() -> Self {
        Self {
            items: Vec::new(),
            index: HashSet::new(),
        }
    }
}

impl<T: Copy + Eq + Hash> IdSet<T> {
    pub fn insert(&mut self, value: T) -> bool {
        let added = self.index.insert(value);
        if added {
            self.items.push(value);
        }
        added
    }

    pub fn remove(&mut self, value: T) -> bool {
        let removed = self.index.remove(&value);
        if removed {
            self.items.retain(|v| *v != value);
        }
        removed
    }

    pub fn contains(&self, value: T) -> bool {
        self.index.contains(&value)
    }

    pub fn iter(&self) -> impl Iterator<Item = T> + '_ {
        self.items.iter().copied()
    }

    pub fn as_slice(&self) -> &[T] {
        &self.items
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub fn clear(&mut self) {
        self.items.clear();
        self.index.clear();
    }
}

impl<T: Copy + Eq + Hash> FromIterator<T> for IdSet<T> {
    fn from_iter<I: IntoIterator<Item = T>>(iter: I) -> Self {
        let mut set = Self::default();
        for value in iter {
            set.insert(value);
        }
        set
    }
}

/// Name -> value map that iterates in insertion order.
#[derive(Debug, Clone)]
pub struct NameMap<V> {
    entries: Vec<Option<(String, V)>>,
    index: HashMap<String, usize>,
}

impl<V> Default for NameMap<V> {
    fn default() -> Self {
        Self {
            entries: Vec::new(),
            index: HashMap::new(),
        }
    }
}

impl<V> NameMap<V> {
    /// Inserts or replaces (a replaced entry keeps its position). Returns the previous value.
    pub fn insert(&mut self, name: impl Into<String>, value: V) -> Option<V> {
        let name = name.into();
        if let Some(&at) = self.index.get(&name) {
            self.entries[at].replace((name, value)).map(|(_, v)| v)
        } else {
            self.index.insert(name.clone(), self.entries.len());
            self.entries.push(Some((name, value)));
            None
        }
    }

    pub fn remove(&mut self, name: &str) -> Option<V> {
        let at = self.index.remove(name)?;
        self.entries[at].take().map(|(_, v)| v)
    }

    pub fn get(&self, name: &str) -> Option<&V> {
        let at = *self.index.get(name)?;
        self.entries[at].as_ref().map(|(_, v)| v)
    }

    pub fn contains_key(&self, name: &str) -> bool {
        self.index.contains_key(name)
    }

    pub fn iter(&self) -> impl Iterator<Item = (&str, &V)> {
        self.entries.iter().flatten().map(|(k, v)| (k.as_str(), v))
    }

    pub fn keys(&self) -> impl Iterator<Item = &str> {
        self.iter().map(|(k, _)| k)
    }

    pub fn values(&self) -> impl Iterator<Item = &V> {
        self.iter().map(|(_, v)| v)
    }

    pub fn len(&self) -> usize {
        self.index.len()
    }

    pub fn is_empty(&self) -> bool {
        self.index.is_empty()
    }

    pub fn clear(&mut self) {
        self.entries.clear();
        self.index.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn name_map_keeps_insertion_order_across_replace_and_remove() {
        let mut map = NameMap::default();
        map.insert("b", 1);
        map.insert("a", 2);
        map.insert("c", 3);
        assert_eq!(map.insert("b", 4), Some(1));
        assert_eq!(map.remove("a"), Some(2));
        map.insert("a", 5);
        assert_eq!(map.keys().collect::<Vec<_>>(), ["b", "c", "a"]);
        assert_eq!(map.len(), 3);
        assert_eq!(map.get("b"), Some(&4));
    }

    #[test]
    fn id_set_deduplicates_in_insertion_order() {
        let mut set: IdSet<u32> = [3, 1, 3, 2].into_iter().collect();
        assert_eq!(set.as_slice(), [3, 1, 2]);
        assert!(set.remove(1));
        assert!(!set.contains(1));
        assert_eq!(set.as_slice(), [3, 2]);
    }
}
