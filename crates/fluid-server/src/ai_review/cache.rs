//! The AI review's result cache (#319): in memory, a few entries, keyed by `cache_key` (change, prompt
//! version, bounds, agent). Nothing is written to disk: results are not persisted beyond this cache.

use std::sync::Arc;

use fluid_core::plugins::result_shapes::PluginFindings;

/// Answers kept; the oldest goes first. A reviewer moves between a few changes, not hundreds.
const ENTRIES: usize = 8;

#[derive(Default)]
pub(super) struct Cache {
    entries: Vec<(String, Arc<PluginFindings>)>,
}

impl Cache {
    pub(super) fn get(&self, key: &str) -> Option<Arc<PluginFindings>> {
        self.entries
            .iter()
            .find(|(stored, _)| stored == key)
            .map(|(_, answer)| answer.clone())
    }

    pub(super) fn put(&mut self, key: String, answer: PluginFindings) {
        self.entries.retain(|(stored, _)| *stored != key);
        self.entries.push((key, Arc::new(answer)));
        if self.entries.len() > ENTRIES {
            self.entries.remove(0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn answer(scope: &str) -> PluginFindings {
        PluginFindings {
            view: "findings".into(),
            scope: scope.into(),
            findings: Vec::new(),
            shown: 0,
            total: 0,
            rules: Vec::new(),
            dropped: None,
        }
    }

    #[test]
    fn a_key_returns_its_answer_and_a_new_answer_replaces_it() {
        let mut cache = Cache::default();
        cache.put("a".into(), answer("one"));
        cache.put("a".into(), answer("two"));
        assert_eq!(cache.get("a").expect("hit").scope, "two");
        assert!(cache.get("b").is_none());
    }

    #[test]
    fn the_oldest_entry_goes_first() {
        let mut cache = Cache::default();
        for n in 0..=ENTRIES {
            cache.put(format!("k{n}"), answer("x"));
        }
        assert!(cache.get("k0").is_none());
        assert!(cache.get("k1").is_some());
        assert!(cache.get(&format!("k{ENTRIES}")).is_some());
    }
}
