//! Per-tab belt and inserter choices: Foreskin's own display data, never part of the solve.
//! Names are item names, so the graph does not need to know which carriers exist.

use crate::links::LinkType;
use crate::quality::ItemQualityPair;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CarrierKind {
    Belt,
    Inserter,
}

/// What one item tab counts its throughput in, instead of the global setting.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CarrierOverride {
    pub side: LinkType,
    pub item: ItemQualityPair,
    pub belt: Option<String>,
    pub inserter: Option<String>,
}

impl CarrierOverride {
    pub fn name(&self, kind: CarrierKind) -> Option<&str> {
        match kind {
            CarrierKind::Belt => self.belt.as_deref(),
            CarrierKind::Inserter => self.inserter.as_deref(),
        }
    }
}

/// Sets or, with `None`, clears one carrier of a tab; an entry with neither left is dropped.
pub(super) fn set(
    list: &mut Vec<CarrierOverride>,
    side: LinkType,
    item: ItemQualityPair,
    kind: CarrierKind,
    name: Option<&str>,
) {
    let found = list.iter().position(|o| o.side == side && o.item == item);
    let index = match found {
        Some(index) => index,
        None if name.is_none() => return,
        None => {
            list.push(CarrierOverride {
                side,
                item,
                belt: None,
                inserter: None,
            });
            list.len() - 1
        }
    };
    let slot = match kind {
        CarrierKind::Belt => &mut list[index].belt,
        CarrierKind::Inserter => &mut list[index].inserter,
    };
    *slot = name.map(str::to_string);
    if list[index].belt.is_none() && list[index].inserter.is_none() {
        list.remove(index);
    }
}

#[cfg(test)]
mod tests {
    use foreskin_data::model::{ItemId, QualityId};

    use super::*;

    fn pair(n: u8) -> ItemQualityPair {
        ItemQualityPair::new(ItemId(n.into()), QualityId(0))
    }

    #[test]
    fn setting_and_clearing_keeps_only_used_entries() {
        let mut list = Vec::new();
        let side = LinkType::Output;
        set(&mut list, side, pair(1), CarrierKind::Belt, None);
        assert!(list.is_empty());
        set(&mut list, side, pair(1), CarrierKind::Belt, Some("a"));
        set(&mut list, side, pair(1), CarrierKind::Inserter, Some("b"));
        set(&mut list, side, pair(2), CarrierKind::Belt, Some("c"));
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].name(CarrierKind::Inserter), Some("b"));
        set(&mut list, side, pair(1), CarrierKind::Belt, None);
        assert_eq!(list[0].belt, None);
        set(&mut list, side, pair(1), CarrierKind::Inserter, None);
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].item, pair(2));
    }
}
