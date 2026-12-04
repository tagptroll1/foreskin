//! Hook for `DataCachePostLoadProcessor.RunAfterPresetParsed`.

use crate::model::DataCache;

/// Runs once all preset objects exist and are linked. Availability, pruning, tech tiers and
/// sorting belong here; none of it is ported yet.
pub(super) fn run_after_preset_parsed(_cache: &mut DataCache) {}
