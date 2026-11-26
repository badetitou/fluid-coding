use super::model::*;
use std::collections::{BTreeMap, HashSet};

/// Stable, readable id for a tag file. The hash keeps ids unique when two symbols share a name.
pub fn tag_id_for(target_key: &str, name: &str) -> String {
    format!("{}-{:016x}", slugify(name), stable_hash(target_key))
}

pub fn tag_file_path(id: &str) -> String {
    format!(".fluid/tags/{id}.json")
}

pub fn find_orphans<'a>(
    tags: &'a [TagAssignment],
    known_keys: &HashSet<String>,
) -> Vec<&'a TagAssignment> {
    tags.iter()
        .filter(|tag| tag.status != TagStatus::Rejected && tag.is_orphan(known_keys))
        .collect()
}

/// In-memory tag index. Persistence lives in the repository; this is the read model.
#[derive(Debug, Clone, Default)]
pub struct TagIndex {
    by_key: BTreeMap<String, TagAssignment>,
}

impl TagIndex {
    pub fn from_tags(tags: impl IntoIterator<Item = TagAssignment>) -> Self {
        let mut index = Self::default();
        for tag in tags {
            index.upsert(tag);
        }
        index
    }

    pub fn upsert(&mut self, tag: TagAssignment) -> Option<TagAssignment> {
        self.by_key.insert(tag.target.key.clone(), tag)
    }

    pub fn get(&self, key: &str) -> Option<&TagAssignment> {
        self.by_key.get(key)
    }

    pub fn len(&self) -> usize {
        self.by_key.len()
    }

    pub fn is_empty(&self) -> bool {
        self.by_key.is_empty()
    }

    pub fn values(&self) -> impl Iterator<Item = &TagAssignment> {
        self.by_key.values()
    }

    pub fn proposals(&self) -> impl Iterator<Item = &TagAssignment> {
        self.values()
            .filter(|tag| tag.status == TagStatus::Proposed)
    }

    pub fn orphans(&self, known_keys: &HashSet<String>) -> Vec<&TagAssignment> {
        self.values()
            .filter(|tag| tag.status != TagStatus::Rejected && tag.is_orphan(known_keys))
            .collect()
    }
}

pub fn stable_hash(value: &str) -> u64 {
    // FNV-1a: stable across builds and platforms, unlike DefaultHasher.
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    for byte in value.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

pub fn slugify(value: &str) -> String {
    let mut slug = String::with_capacity(value.len());
    let mut previous_dash = false;
    for ch in value.chars() {
        if ch.is_ascii_alphanumeric() {
            slug.push(ch.to_ascii_lowercase());
            previous_dash = false;
        } else if !previous_dash && !slug.is_empty() {
            slug.push('-');
            previous_dash = true;
        }
    }
    while slug.ends_with('-') {
        slug.pop();
    }
    if slug.is_empty() { "tag".into() } else { slug }
}
