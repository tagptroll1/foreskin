//! Shares one image list entry between objects with the same icon (`EnabledObjectsIconIndex.cs`).

use std::collections::HashMap;

use crate::model::Icon;

/// Distinct icons in order of first use; index 0 is the unknown icon.
#[derive(Debug, Clone)]
pub struct EnabledObjectsIconIndex {
    icons: Vec<Icon>,
    index: HashMap<Icon, usize>,
}

impl Default for EnabledObjectsIconIndex {
    fn default() -> Self {
        Self {
            icons: vec![Icon::Unknown],
            index: HashMap::from([(Icon::Unknown, 0)]),
        }
    }
}

impl EnabledObjectsIconIndex {
    pub fn image_index(&mut self, icon: &Icon) -> usize {
        if let Some(&at) = self.index.get(icon) {
            return at;
        }
        let at = self.icons.len();
        self.icons.push(icon.clone());
        self.index.insert(icon.clone(), at);
        at
    }

    pub fn icons(&self) -> &[Icon] {
        &self.icons
    }
}
