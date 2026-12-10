//! What the tag resolver reads from the project (ADR-0070): the Cargo workspace members, and the Model's
//! entities reduced to `TagFacts`. This is the only place that maps Model kinds to tag kinds.

use std::{
    collections::{HashMap, HashSet},
    fs,
    path::Path,
};

use fluid_core::{CrateMember, EntityFact, RelationFact, TagFacts, TagKind};
use model_factory::{EntityKind, EntityRef, Model, RelationKind};

/// The members of the Cargo workspace at `root`: `members = [...]` of the root manifest, `dir/*` expanded
/// one level. Not a Cargo workspace: no members, so crate rules and generators have nothing to match.
pub fn workspace_members(root: &Path) -> Vec<CrateMember> {
    let Ok(manifest) = fs::read_to_string(root.join("Cargo.toml")) else {
        return Vec::new();
    };
    let mut members = Vec::new();
    for pattern in member_patterns(&manifest) {
        let dirs: Vec<String> = match pattern.strip_suffix("/*") {
            Some(parent) => list_dirs(root, parent),
            None => vec![pattern],
        };
        for dir in dirs {
            if let Some(member) = member_at(root, &dir) {
                members.push(member);
            }
        }
    }
    members.sort_by(|a, b| a.name.cmp(&b.name));
    members.dedup_by(|a, b| a.dir == b.dir);
    members
}

/// The quoted strings of `members = [ ... ]` under `[workspace]`.
fn member_patterns(manifest: &str) -> Vec<String> {
    let mut in_workspace = false;
    let mut in_members = false;
    let mut found = Vec::new();
    for line in manifest.lines() {
        let line = line.split('#').next().unwrap_or("").trim();
        if line.starts_with('[') {
            in_workspace = line == "[workspace]";
            in_members = false;
        }
        if in_workspace && line.starts_with("members") {
            in_members = true;
        }
        if in_members {
            let mut quoted = line.split('"');
            quoted.next();
            found.extend(quoted.step_by(2).map(str::to_string));
            if line.contains(']') {
                in_members = false;
            }
        }
    }
    found
}

fn list_dirs(root: &Path, parent: &str) -> Vec<String> {
    let Ok(entries) = fs::read_dir(root.join(parent)) else {
        return Vec::new();
    };
    let mut dirs: Vec<String> = entries
        .filter_map(Result::ok)
        .filter(|entry| entry.path().is_dir())
        .filter_map(|entry| entry.file_name().into_string().ok())
        .map(|name| format!("{parent}/{name}"))
        .collect();
    dirs.sort();
    dirs
}

fn member_at(root: &Path, dir: &str) -> Option<CrateMember> {
    let dir = dir.trim_matches('/');
    let text = fs::read_to_string(root.join(dir).join("Cargo.toml")).ok()?;
    let package = text
        .lines()
        .skip_while(|line| line.trim() != "[package]")
        .skip(1)
        .take_while(|line| !line.trim().starts_with('['))
        .find_map(|line| {
            let (key, value) = line.split_once('=')?;
            (key.trim() == "name").then(|| value.trim().trim_matches('"').to_string())
        });
    let fallback = dir.rsplit('/').next().unwrap_or(dir).to_string();
    Some(CrateMember {
        name: package.unwrap_or(fallback),
        dir: format!("{dir}/"),
    })
}

fn tag_kind(entity: EntityRef<'_>) -> Option<TagKind> {
    if entity.external() {
        return None;
    }
    match entity.kind() {
        EntityKind::Namespace | EntityKind::File => Some(TagKind::Module),
        EntityKind::Class
        | EntityKind::Interface
        | EntityKind::Trait
        | EntityKind::Enum
        | EntityKind::Struct
        | EntityKind::TypeAlias => Some(TagKind::Type),
        EntityKind::Method | EntityKind::Constructor | EntityKind::Function => {
            Some(TagKind::Function)
        }
        _ => None,
    }
}

/// The nearest entity from `entity` upward (itself included) that tags can reach.
fn lift<'m>(entity: EntityRef<'m>, kept: &HashSet<u32>, ids: &HashMap<u32, u32>) -> Option<u32> {
    std::iter::once(entity)
        .chain(entity.ancestors())
        .find_map(|e| {
            ids.get(&index_of(e))
                .filter(|_| kept.contains(&index_of(e)))
        })
        .copied()
}

fn index_of(entity: EntityRef<'_>) -> u32 {
    u32::try_from(entity.id().index()).unwrap_or(u32::MAX)
}

/// The Model has no crate kind: a Rust crate is the directory namespace of its workspace member (its key
/// ends with the member directory), or a top-level namespace that carries the member's name.
fn is_member_root(
    entity: EntityRef<'_>,
    parent: Option<EntityRef<'_>>,
    members: &[CrateMember],
) -> bool {
    if entity.file().is_some() {
        return false;
    }
    let key = entity.key().replace('`', "");
    let name = entity.name().replace('-', "_");
    members
        .iter()
        .any(|m| key.ends_with(&m.dir) || (parent.is_none() && m.name.replace('-', "_") == name))
}

/// Reduces the Model to tag facts. A namespace that is a workspace member's root (`is_member_root`) is the
/// crate. Entities tags cannot reach (fields, externals) are skipped and their relations are lifted to
/// the nearest entity that is kept.
pub fn tag_facts(model: &Model, members: &[CrateMember]) -> TagFacts {
    let mut kept = HashSet::new();
    let mut ids = HashMap::new();
    let mut entities = Vec::new();
    for entity in model.entities() {
        let Some(mut kind) = tag_kind(entity) else {
            continue;
        };
        let parent = entity.ancestors().find(|a| tag_kind(*a).is_some());
        if entity.kind() == EntityKind::Namespace && is_member_root(entity, parent, members) {
            kind = TagKind::Crate;
        }
        let at = index_of(entity);
        ids.insert(at, u32::try_from(entities.len()).unwrap_or(u32::MAX));
        kept.insert(at);
        entities.push(EntityFact {
            key: entity.key().to_string(),
            name: entity.name().to_string(),
            kind,
            file: entity.file().map(str::to_string),
            parent: parent.map(|p| p.key().to_string()),
        });
    }
    let mut seen = HashSet::new();
    let mut relations = Vec::new();
    for relation in model.relations() {
        let (Some(from), Some(to)) = (
            lift(relation.from(), &kept, &ids),
            lift(relation.to(), &kept, &ids),
        ) else {
            continue;
        };
        let calls = matches!(relation.kind(), RelationKind::Calls);
        if from != to && seen.insert((from, to, calls)) {
            relations.push(RelationFact {
                from: entities[from as usize].key.clone(),
                to: entities[to as usize].key.clone(),
                calls,
            });
        }
    }
    TagFacts {
        entities,
        relations,
        members: members.to_vec(),
    }
}

#[cfg(test)]
#[path = "tags_facts_tests.rs"]
mod tests;
