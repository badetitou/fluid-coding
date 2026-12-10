//! What the resolver knows about the project's entities. `fluid-index` builds these from the Model;
//! `fluid-core` never sees a `model-*` type (ADR-0070).

use std::collections::HashMap;

use super::TagKind;

/// One Model entity, reduced to what tags need. `key` is the Model entity key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EntityFact {
    pub key: String,
    pub name: String,
    pub kind: TagKind,
    /// Path relative to the Model root, `/` separators.
    pub file: Option<String>,
    /// The key of the containing entity.
    pub parent: Option<String>,
}

/// A directed relation between two entity keys.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RelationFact {
    pub from: String,
    pub to: String,
    /// A call; every relation also counts as a dependency of `from` on `to`.
    pub calls: bool,
}

/// A Cargo workspace member.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CrateMember {
    pub name: String,
    /// The member's directory with a trailing `/`, such as `crates/model-core/`.
    pub dir: String,
}

impl CrateMember {
    /// A member in the conventional `crates/<name>/` directory.
    pub fn conventional(name: &str) -> Self {
        Self {
            name: name.to_string(),
            dir: format!("crates/{name}/"),
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TagFacts {
    pub entities: Vec<EntityFact>,
    pub relations: Vec<RelationFact>,
    pub members: Vec<CrateMember>,
}

/// Indexes over [`TagFacts`], built once per resolution.
pub(crate) struct FactIndex<'a> {
    pub(crate) facts: &'a TagFacts,
    pub(crate) by_key: HashMap<&'a str, usize>,
    pub(crate) parent: Vec<Option<usize>>,
    /// Index into `facts.members`.
    pub(crate) crate_of: Vec<Option<usize>>,
}

fn normalized(name: &str) -> String {
    name.replace('-', "_")
}

impl<'a> FactIndex<'a> {
    pub(crate) fn new(facts: &'a TagFacts) -> Self {
        let by_key: HashMap<&str, usize> = facts
            .entities
            .iter()
            .enumerate()
            .map(|(i, e)| (e.key.as_str(), i))
            .collect();
        let parent = facts
            .entities
            .iter()
            .map(|e| e.parent.as_deref().and_then(|p| by_key.get(p).copied()))
            .collect();
        let mut index = Self {
            facts,
            by_key,
            parent,
            crate_of: Vec::new(),
        };
        index.crate_of = index.derive_crates();
        index
    }

    pub(crate) fn crate_name(&self, entity: usize) -> Option<&'a str> {
        self.crate_of[entity].map(|m| self.facts.members[m].name.as_str())
    }

    /// The entity itself and its ancestors, nearest first. Bounded, so a parent cycle ends.
    pub(crate) fn chain(&self, entity: usize) -> impl Iterator<Item = usize> + '_ {
        let mut cur = Some(entity);
        let mut left = self.parent.len() + 1;
        std::iter::from_fn(move || {
            left = left.checked_sub(1)?;
            let here = cur?;
            cur = self.parent[here];
            Some(here)
        })
    }

    fn member_by_name(&self, name: &str) -> Option<usize> {
        let wanted = normalized(name);
        self.facts
            .members
            .iter()
            .position(|m| normalized(&m.name) == wanted)
    }

    fn member_of_path(&self, path: &str) -> Option<usize> {
        let path = path.trim_start_matches("./");
        let mut best: Option<(usize, usize)> = None;
        for (i, member) in self.facts.members.iter().enumerate() {
            let longer = best.is_none_or(|(_, len)| member.dir.len() > len);
            if longer && path.starts_with(&member.dir) {
                best = Some((i, member.dir.len()));
            }
        }
        best.map(|(i, _)| i)
    }

    fn member_in_key(&self, key: &str) -> Option<usize> {
        key.split(|c: char| !(c.is_alphanumeric() || c == '_' || c == '-'))
            .filter(|token| !token.is_empty())
            .find_map(|token| self.member_by_name(token))
    }

    /// File path first (longest member directory), then the files below a namespace, then its key.
    fn derive_crates(&self) -> Vec<Option<usize>> {
        let entities = &self.facts.entities;
        let mut crate_of: Vec<Option<usize>> = entities
            .iter()
            .map(|e| match &e.file {
                Some(file) => self.member_of_path(file),
                None if e.kind == TagKind::Crate => self.member_by_name(&e.name),
                None => None,
            })
            .collect();
        let mut below: HashMap<usize, HashMap<usize, usize>> = HashMap::new();
        for (i, member) in crate_of.iter().enumerate() {
            let Some(member) = member else { continue };
            for ancestor in self.chain(i).skip(1) {
                if crate_of[ancestor].is_none() && entities[ancestor].file.is_none() {
                    *below
                        .entry(ancestor)
                        .or_default()
                        .entry(*member)
                        .or_default() += 1;
                }
            }
        }
        for (i, entity) in entities.iter().enumerate() {
            if crate_of[i].is_some() {
                continue;
            }
            let majority = below.get(&i).and_then(|counts| {
                counts
                    .iter()
                    .max_by_key(|(member, count)| (**count, std::cmp::Reverse(**member)))
                    .map(|(member, _)| *member)
            });
            crate_of[i] = majority.or_else(|| self.member_in_key(&entity.key));
        }
        crate_of
    }
}
