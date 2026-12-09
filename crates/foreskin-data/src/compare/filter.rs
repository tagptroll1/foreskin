//! The filters of the comparator form (`PresetComparatorForm.UpdateFilteredLists`).

use super::{Entry, Match, Pair, Section};

#[derive(Debug, Clone)]
pub struct Filter {
    pub text: String,
    pub hide_equal: bool,
    pub hide_similar: bool,
    pub show_unavailable: bool,
}

impl Default for Filter {
    /// "Hide Equal" starts checked.
    fn default() -> Self {
        Self {
            text: String::new(),
            hide_equal: true,
            hide_similar: false,
            show_unavailable: false,
        }
    }
}

/// What the four lists show.
#[derive(Debug, Default)]
pub struct Filtered<'a> {
    pub left_only: Vec<&'a Entry>,
    pub both: Vec<&'a Pair>,
    pub right_only: Vec<&'a Entry>,
}

impl Filter {
    fn text_matches(&self, entry: &Entry) -> bool {
        let filter = self.text.to_lowercase();
        entry.name.to_lowercase().contains(&filter) || entry.friendly_name.to_lowercase().contains(&filter)
    }

    fn shows_exclusive(&self, entry: &Entry) -> bool {
        (self.show_unavailable || entry.available) && self.text_matches(entry)
    }

    /// A pair stays together: it shows if either side fits, so the two lists keep their rows
    /// aligned.
    fn shows_pair(&self, pair: &Pair) -> bool {
        (self.show_unavailable || pair.left.available || pair.right.available)
            && !(self.hide_equal && pair.status == Match::Equal)
            && !(self.hide_similar && pair.status == Match::Similar)
            && (self.text_matches(&pair.left) || self.text_matches(&pair.right))
    }

    pub fn apply<'a>(&self, section: &'a Section) -> Filtered<'a> {
        Filtered {
            left_only: section.left_only.iter().filter(|e| self.shows_exclusive(e)).collect(),
            both: section.both.iter().filter(|p| self.shows_pair(p)).collect(),
            right_only: section.right_only.iter().filter(|e| self.shows_exclusive(e)).collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(name: &str, available: bool) -> Entry {
        Entry {
            name: name.to_string(),
            friendly_name: name.to_uppercase(),
            available,
            details: String::new(),
        }
    }

    fn pair(name: &str, status: Match) -> Pair {
        Pair {
            left: entry(name, true),
            right: entry(name, true),
            status,
        }
    }

    fn section() -> Section {
        Section {
            left_only: vec![entry("gear", true), entry("hidden-gear", false)],
            both: vec![
                pair("same", Match::Equal),
                pair("alike", Match::Similar),
                pair("other", Match::Different),
            ],
            right_only: vec![entry("pipe", true)],
        }
    }

    #[test]
    fn equal_pairs_and_unavailable_objects_are_hidden_by_default() {
        let section = section();
        let shown = Filter::default().apply(&section);
        assert_eq!(shown.left_only.len(), 1);
        assert_eq!(shown.both.len(), 2);
        assert_eq!(shown.right_only.len(), 1);
    }

    #[test]
    fn the_checkboxes_widen_and_narrow_the_lists() {
        let section = section();
        let filter = Filter {
            hide_equal: false,
            hide_similar: true,
            show_unavailable: true,
            ..Filter::default()
        };
        let shown = filter.apply(&section);
        assert_eq!(shown.left_only.len(), 2);
        let names: Vec<&str> = shown.both.iter().map(|p| p.left.name.as_str()).collect();
        assert_eq!(names, ["same", "other"]);
    }

    #[test]
    fn the_text_matches_names_and_friendly_names_ignoring_case() {
        let section = section();
        let filter = Filter {
            text: "PIP".to_string(),
            ..Filter::default()
        };
        let shown = filter.apply(&section);
        assert!(shown.left_only.is_empty() && shown.both.is_empty());
        assert_eq!(shown.right_only.len(), 1);
    }
}
