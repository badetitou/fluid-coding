//! A set of draft issues proposed by the intake agent (#99): several issues that either link to each
//! other (no parent) or attach to a parent issue that is also in the set. The whole set is replaced
//! on each round, so the agent edits it by returning the complete result.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// Keeps one proposal reviewable on screen; a larger idea should be split into several intakes.
pub(crate) const MAX_SET_ITEMS: usize = 20;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct IntakeSetItem {
    /// A short id unique inside the set, used by `parent` and `related`.
    #[serde(rename = "ref")]
    pub item_ref: String,
    pub title: String,
    #[serde(default)]
    pub body: String,
    /// The `ref` of the parent issue in this set, or `None` for an issue without a parent.
    #[serde(default)]
    pub parent: Option<String>,
    /// The `ref`s of issues linked to this one without a parent relation.
    #[serde(default)]
    pub related: Vec<String>,
}

/// Trims every field, drops blank links, and checks the set: unique refs, known links, no self link
/// and no parent cycle. Errors are returned as text for the caller's typed error.
pub(crate) fn normalize_set(items: &mut [IntakeSetItem]) -> Result<(), String> {
    for item in items.iter_mut() {
        item.item_ref = item.item_ref.trim().to_string();
        item.title = item.title.trim().to_string();
        item.body = item.body.trim().to_string();
        item.parent = item
            .parent
            .take()
            .map(|parent| parent.trim().to_string())
            .filter(|parent| !parent.is_empty());
        item.related = item
            .related
            .iter()
            .map(|related| related.trim().to_string())
            .filter(|related| !related.is_empty())
            .collect();
    }
    validate_set(items)
}

fn validate_set(items: &[IntakeSetItem]) -> Result<(), String> {
    if items.len() > MAX_SET_ITEMS {
        return Err(format!(
            "the agent set has more than {MAX_SET_ITEMS} issues"
        ));
    }
    let mut by_ref: BTreeMap<&str, &IntakeSetItem> = BTreeMap::new();
    for item in items {
        if item.item_ref.is_empty() {
            return Err("an agent set issue has a blank ref".into());
        }
        if item.title.is_empty() {
            return Err("an agent set issue has a blank title".into());
        }
        if by_ref.insert(item.item_ref.as_str(), item).is_some() {
            return Err(format!("the agent set repeats the ref '{}'", item.item_ref));
        }
    }
    for item in items {
        if let Some(parent) = &item.parent {
            if !by_ref.contains_key(parent.as_str()) {
                return Err(format!("the parent '{parent}' is not in the agent set"));
            }
        }
        for related in &item.related {
            if related == &item.item_ref {
                return Err(format!("the issue '{}' is linked to itself", item.item_ref));
            }
            if !by_ref.contains_key(related.as_str()) {
                return Err(format!(
                    "the linked issue '{related}' is not in the agent set"
                ));
            }
        }
        check_parent_chain(item, &by_ref, items.len())?;
    }
    Ok(())
}

/// Walks the parent chain; more steps than there are issues means a cycle.
fn check_parent_chain(
    item: &IntakeSetItem,
    by_ref: &BTreeMap<&str, &IntakeSetItem>,
    limit: usize,
) -> Result<(), String> {
    let mut current = item.parent.as_deref();
    for _ in 0..=limit {
        let Some(parent) = current else {
            return Ok(());
        };
        current = by_ref.get(parent).and_then(|found| found.parent.as_deref());
    }
    Err(format!("the parent chain of '{}' loops", item.item_ref))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(item_ref: &str, parent: Option<&str>, related: &[&str]) -> IntakeSetItem {
        IntakeSetItem {
            item_ref: item_ref.into(),
            title: format!("Issue {item_ref}"),
            body: String::new(),
            parent: parent.map(str::to_string),
            related: related.iter().map(|value| value.to_string()).collect(),
        }
    }

    #[test]
    fn accepts_linked_issues_and_a_parent_with_children() {
        let mut items = vec![
            item("p", None, &[]),
            item("a", Some("p"), &["b"]),
            item("b", Some(" p "), &[]),
        ];
        normalize_set(&mut items).expect("valid set");
        assert_eq!(items[2].parent.as_deref(), Some("p"));
    }

    #[test]
    fn rejects_duplicate_refs_unknown_links_and_self_links() {
        let mut dup = vec![item("a", None, &[]), item("a", None, &[])];
        assert!(normalize_set(&mut dup).is_err());
        let mut unknown = vec![item("a", Some("ghost"), &[])];
        assert!(normalize_set(&mut unknown).is_err());
        let mut related = vec![item("a", None, &["ghost"])];
        assert!(normalize_set(&mut related).is_err());
        let mut own = vec![item("a", None, &["a"])];
        assert!(normalize_set(&mut own).is_err());
        let mut own_parent = vec![item("a", Some("a"), &[])];
        assert!(normalize_set(&mut own_parent).is_err());
    }

    #[test]
    fn rejects_a_parent_cycle() {
        let mut cycle = vec![item("a", Some("b"), &[]), item("b", Some("a"), &[])];
        assert!(normalize_set(&mut cycle).is_err());
    }

    #[test]
    fn rejects_blank_fields_and_oversized_sets() {
        let mut blank = vec![IntakeSetItem {
            title: " ".into(),
            ..item("a", None, &[])
        }];
        assert!(normalize_set(&mut blank).is_err());
        let mut blank_ref = vec![item(" ", None, &[])];
        assert!(normalize_set(&mut blank_ref).is_err());
        let mut too_many: Vec<IntakeSetItem> = (0..=MAX_SET_ITEMS)
            .map(|index| item(&index.to_string(), None, &[]))
            .collect();
        assert!(normalize_set(&mut too_many).is_err());
    }
}
