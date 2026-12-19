//! What one machine of a recipe node moves through a tab, for the inserter badge.

use foreskin_data::model::EntityKind;

use super::Session;
use crate::links::LinkType;
use crate::nodes::{Node, NodeKind};

/// The tab rate over the (fractional) machine count; None where inserters do not feed the
/// machine: no rate or machines, or the output of a drill, which drops it itself.
pub(super) fn per_machine_rate(kind: EntityKind, side: LinkType, rate: f64, machines: f64) -> Option<f64> {
    let drops_itself = kind == EntityKind::Miner && side == LinkType::Output;
    let valid = rate > 0.0 && rate.is_finite() && machines > 0.0 && machines.is_finite();
    (valid && !drops_itself).then(|| rate / machines)
}

impl Session {
    /// The machine kind and full speed machine count of a node with buildings; plants count
    /// tiles, not towers, so they have none.
    pub(super) fn machines_of(&self, node: &Node) -> Option<(EntityKind, f64)> {
        let NodeKind::Recipe(recipe) = node.kind() else {
            return None;
        };
        let kind = self.data()[recipe.assembler()].kind;
        Some((kind, self.graph.actual_set_value(self.data(), node.id())))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rate_over_machines_unrounded() {
        let rate = |kind, side| per_machine_rate(kind, side, 10.0, 2.5);
        assert_eq!(rate(EntityKind::Assembler, LinkType::Input), Some(4.0));
        assert_eq!(rate(EntityKind::Assembler, LinkType::Output), Some(4.0));
    }

    #[test]
    fn drills_only_skip_their_output() {
        assert_eq!(per_machine_rate(EntityKind::Miner, LinkType::Output, 10.0, 2.0), None);
        assert_eq!(
            per_machine_rate(EntityKind::Miner, LinkType::Input, 10.0, 2.0),
            Some(5.0)
        );
    }

    #[test]
    fn no_rate_or_no_machines_gives_none() {
        let kind = EntityKind::Assembler;
        assert_eq!(per_machine_rate(kind, LinkType::Input, 0.0, 2.0), None);
        assert_eq!(per_machine_rate(kind, LinkType::Input, 10.0, 0.0), None);
        assert_eq!(per_machine_rate(kind, LinkType::Input, 10.0, f64::NAN), None);
        assert_eq!(per_machine_rate(kind, LinkType::Input, 10.0, f64::INFINITY), None);
    }
}
