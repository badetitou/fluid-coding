//! The containment tree of the architectural map and the relations between its nodes (ADR-0081).
//!
//! `ModelIndex` keeps every entity's parent, which Structure's graph discards. This module turns it
//! into the tree the map draws: workspace crates (found from `Cargo.toml` files, the Model has no
//! crate entity) hold directories, files, types and callables. Fields and constants are not nodes: they
//! stand for the type or file that holds them, so their relations still count. An `impl` block stands
//! for the type it implements. One pass over the Model, kept per generation; a request never reads
//! the Model again to answer.

use std::{collections::HashMap, path::Path};

use model_factory::{EntityKind, EntityRef, Model};

use crate::{
    tags_map_crates::{finalize, first_file_below, is_under, join, package_name},
    tags_map_source::CRATE_PREFIX,
};

const NONE: u32 = u32::MAX;

/// One box of the tree. Parents come before their children in [`MapGraph::nodes`].
#[derive(Debug, Clone)]
pub struct MapNode {
    pub key: String,
    pub name: String,
    pub kind: String,
    pub file: Option<String>,
    pub parent: Option<u32>,
    pub children: Vec<u32>,
    /// Entities inside, itself included.
    pub size: u32,
}

/// The tree, the entity-to-node map and the relations aggregated between nodes.
#[derive(Debug, Default)]
pub struct MapGraph {
    pub nodes: Vec<MapNode>,
    pub by_key: HashMap<String, u32>,
    /// Top-level nodes: the workspace crates, and whatever lies outside any crate.
    pub tops: Vec<u32>,
    /// The workspace crate nodes, by name.
    pub crates: Vec<u32>,
    /// `(from, to, weight)` between distinct nodes, sorted.
    pub relations: Vec<(u32, u32, u32)>,
    /// Node standing for each Model entity (by entity index); `u32::MAX` for none.
    pub of_entity: Vec<u32>,
}

impl MapGraph {
    /// The seed when the request names none: every workspace crate, else every top-level node.
    pub fn default_seed(&self) -> &[u32] {
        if self.crates.is_empty() {
            &self.tops
        } else {
            &self.crates
        }
    }

    pub fn node_of(&self, entity_index: usize) -> Option<u32> {
        self.of_entity
            .get(entity_index)
            .copied()
            .filter(|node| *node != NONE)
    }

    /// Whether `ancestor` is `node` or contains it.
    pub fn contains(&self, ancestor: u32, node: u32) -> bool {
        let mut at = Some(node);
        while let Some(current) = at {
            if current == ancestor {
                return true;
            }
            at = self.nodes[current as usize].parent;
        }
        false
    }

    /// Builds the tree of `model`; `root` is where its relative file paths start.
    pub fn build(model: &Model, root: &Path) -> Self {
        let mut builder = Builder {
            model,
            root,
            graph: Self::default(),
            memo: vec![None; model.entity_count()],
            dirs: HashMap::new(),
            crates: Vec::new(),
        };
        for entity in model.entities() {
            builder.resolve(entity);
        }
        builder.finish()
    }
}

struct CrateDir {
    name: String,
    dir: String,
    node: Option<u32>,
}

struct Builder<'m> {
    model: &'m Model,
    root: &'m Path,
    graph: MapGraph,
    /// Per entity: not visited yet, or the node standing for it (`None`: not drawn).
    memo: Vec<Option<Option<u32>>>,
    /// Nearest crate of each directory, by relative path.
    dirs: HashMap<String, Option<usize>>,
    crates: Vec<CrateDir>,
}

enum Class {
    Shown,
    Hidden,
    Impl,
}

fn class_of(entity: EntityRef<'_>) -> Class {
    if entity.kind_name() == "rust.impl" {
        return Class::Impl;
    }
    match entity.kind() {
        EntityKind::Field | EntityKind::Property | EntityKind::Constant | EntityKind::Variable => {
            Class::Hidden
        }
        _ => Class::Shown,
    }
}

impl<'m> Builder<'m> {
    /// The node standing for `entity`: itself, or the node of what holds it.
    fn resolve(&mut self, entity: EntityRef<'m>) -> Option<u32> {
        let index = entity.id().index();
        if let Some(done) = self.memo.get(index).copied().flatten() {
            return done;
        }
        // Marked before the walk: a cycle of owners answers "not drawn" instead of recursing forever.
        if let Some(slot) = self.memo.get_mut(index) {
            *slot = Some(None);
        }
        let node = if entity.external() {
            None
        } else {
            match class_of(entity) {
                Class::Hidden => entity.parent().and_then(|parent| self.resolve(parent)),
                Class::Impl => self.impl_owner(entity),
                Class::Shown => self.shown(entity),
            }
        };
        if let Some(slot) = self.memo.get_mut(index) {
            *slot = Some(node);
        }
        node
    }

    /// An `impl X` stands for the type `X` next to it, else for what holds the block.
    fn impl_owner(&mut self, block: EntityRef<'m>) -> Option<u32> {
        let parent = block.parent()?;
        // Another `impl` block can be a type of the same name (two `impl Foo` in one module): it must
        // not be taken for the owner, or the two blocks would stand for each other forever.
        let owner = parent.children().find(|sibling| {
            sibling.id() != block.id()
                && sibling.kind().is_type()
                && sibling.kind_name() != "rust.impl"
                && sibling.name() == block.name()
        });
        self.resolve(owner.unwrap_or(parent))
    }

    fn shown(&mut self, entity: EntityRef<'m>) -> Option<u32> {
        let kind = match entity.kind() {
            EntityKind::Namespace | EntityKind::File => "module",
            _ => entity.kind_name(),
        };
        let is_dir = entity.kind() == EntityKind::Namespace && entity.file().is_none();
        if !is_dir && entity.file().is_none() {
            return None;
        }
        let (file, dir) = if is_dir {
            let (file, levels) = first_file_below(entity, 0)?;
            let mut parts: Vec<&str> = file.split('/').collect();
            parts.pop();
            parts.truncate(parts.len().checked_sub(levels - 1)?);
            let dir = parts.join("/");
            (file, Some(dir))
        } else {
            (entity.file()?.to_string(), None)
        };
        let crate_index = self.crate_of(&file);
        if let (Some(dir), Some(index)) = (&dir, crate_index) {
            // The crate box stands for its directory and its `src`.
            let crate_dir = self.crates[index].dir.clone();
            if is_under(dir, &crate_dir) || *dir == join(&crate_dir, "src") {
                return Some(self.crate_node(index));
            }
        }
        let parent = match entity.parent() {
            Some(parent) => self.resolve(parent),
            None => None,
        };
        let parent = match (parent, crate_index) {
            (Some(parent), _) => Some(parent),
            (None, Some(index)) => Some(self.crate_node(index)),
            (None, None) => None,
        };
        let file = dir.is_none().then_some(file);
        Some(self.add(
            entity.key().to_string(),
            entity.name().to_string(),
            kind,
            file,
            parent,
        ))
    }

    fn add(
        &mut self,
        key: String,
        name: String,
        kind: &str,
        file: Option<String>,
        parent: Option<u32>,
    ) -> u32 {
        let id = u32::try_from(self.graph.nodes.len()).unwrap_or(NONE - 1);
        self.graph.by_key.insert(key.clone(), id);
        self.graph.nodes.push(MapNode {
            key,
            name,
            kind: kind.to_string(),
            file,
            parent,
            children: Vec::new(),
            size: 1,
        });
        match parent {
            Some(parent) => self.graph.nodes[parent as usize].children.push(id),
            None => self.graph.tops.push(id),
        }
        id
    }

    /// The nearest workspace crate holding the relative `path`, found by `Cargo.toml` files.
    fn crate_of(&mut self, path: &str) -> Option<usize> {
        let mut dir = path.rsplit_once('/').map_or("", |(dir, _)| dir);
        let mut walked = Vec::new();
        let found = loop {
            if let Some(known) = self.dirs.get(dir) {
                break *known;
            }
            walked.push(dir.to_string());
            if let Some(name) = package_name(self.root, dir) {
                self.crates.push(CrateDir {
                    name,
                    dir: dir.to_string(),
                    node: None,
                });
                break Some(self.crates.len() - 1);
            }
            match dir.rsplit_once('/') {
                Some((parent, _)) => dir = parent,
                None if dir.is_empty() => break None,
                None => dir = "",
            }
        };
        for dir in walked {
            self.dirs.insert(dir, found);
        }
        found
    }

    /// The node of crate `index`, created at first use so it precedes everything inside it.
    fn crate_node(&mut self, index: usize) -> u32 {
        if let Some(node) = self.crates[index].node {
            return node;
        }
        let (name, dir) = (
            self.crates[index].name.clone(),
            self.crates[index].dir.clone(),
        );
        let mut key = format!("{CRATE_PREFIX}{name}");
        if self.graph.by_key.contains_key(&key) {
            key = format!("{key}@{dir}");
        }
        let node = self.add(key, name, "crate", Some(join(&dir, "Cargo.toml")), None);
        self.crates[index].node = Some(node);
        self.graph.crates.push(node);
        node
    }

    fn finish(mut self) -> MapGraph {
        self.graph.of_entity = self
            .memo
            .iter()
            .map(|node| node.flatten().unwrap_or(NONE))
            .collect();
        finalize(&mut self.graph, self.model);
        self.graph
    }
}
