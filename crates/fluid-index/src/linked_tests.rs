//! Linked tests (#290, ADR-0066): which changed entities a test reaches within a few hops.
//!
//! One forward walk starts from every entity that lives in test code and follows `calls` and
//! `references` out of it, so the cost is one pass over the tests' neighbourhood, not one walk per
//! changed entity. Test code is recognised by a path rule of our own (`is_test_path`) because
//! Structure's `test` layer is empty for Java and Pharo. The walk only says "a test reaches this
//! entity"; it never says "tested" or "covered", and no link means unknown, not untested.

use std::collections::{HashMap, HashSet};

use model_factory::{
    EntityRef,
    core::{EntityId, Model, Provenance, RelationKind},
};

/// Hops from a test entity to a changed one.
pub const MAX_TEST_HOPS: u32 = 3;

/// The path rule, quoted in the result so a reader can see what "test code" meant.
pub const TEST_RULE: &str = "a file is test code when a directory is test, tests, testing, spec, specs, __tests__ or ends in -Test/-Tests (not under src/main), or its name is test_*, *_test, *_tests, *_spec, *Test, *Tests, *TestCase, *Spec, *IT, *ITCase, *.test.* or *.spec.*";

/// Whether a repository-relative path (`/` separated) is test code under `TEST_RULE`.
pub fn is_test_path(path: &str) -> bool {
    let mut parts: Vec<&str> = path.split('/').filter(|part| !part.is_empty()).collect();
    let Some(name) = parts.pop() else {
        return false;
    };
    let directory = |part: &&str| {
        let lower = part.to_ascii_lowercase();
        matches!(
            lower.as_str(),
            "test" | "tests" | "testing" | "spec" | "specs" | "__tests__"
        ) || lower.ends_with("-test")
            || lower.ends_with("-tests")
    };
    // Production code of a test library (`spring-boot-test/src/main/...`) is not test code.
    let in_main = parts.windows(2).any(|pair| pair == ["src", "main"]);
    if !in_main && parts.iter().any(directory) {
        return true;
    }
    let lower = name.to_ascii_lowercase();
    if lower.contains(".test.") || lower.contains(".spec.") {
        return true;
    }
    let stem = name.split('.').next().unwrap_or(name);
    let lower_stem = stem.to_ascii_lowercase();
    lower_stem.starts_with("test_")
        || lower_stem.ends_with("_test")
        || lower_stem.ends_with("_tests")
        || lower_stem.ends_with("_spec")
        || (stem.len() > 4
            && ["Test", "Tests", "TestCase", "ITCase", "Spec"]
                .iter()
                .any(|suffix| stem.ends_with(suffix) && stem.len() > suffix.len()))
        || ends_in_it(stem)
}

/// `FooIT`: an upper-case `IT` right after a lower-case letter (not `EDIT`, not `IT`).
fn ends_in_it(stem: &str) -> bool {
    stem.strip_suffix("IT")
        .and_then(|head| head.chars().last())
        .is_some_and(|c| c.is_ascii_lowercase())
}

/// How a changed entity is reached by test code.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TestLink {
    /// Name and file of the nearest test entity.
    pub test: String,
    pub test_file: String,
    pub hops: u32,
    /// An edge on the path is syntax-only (name matched): the link may be wrong.
    pub approximate: bool,
}

/// The result of one walk.
#[derive(Debug, Default)]
pub struct TestWalk {
    /// Entities that live in test files.
    pub test_entities: usize,
    pub test_files: usize,
    links: HashMap<EntityId, TestLink>,
}

impl TestWalk {
    /// The link of `key`, when a test reaches it. `None` means none found.
    pub fn link(&self, model: &Model, key: &str) -> Option<&TestLink> {
        self.links.get(&model.by_key(key)?.id())
    }
}

/// Whether `entity` lives in test code.
pub fn in_tests(entity: EntityRef<'_>) -> bool {
    !entity.external() && entity.file().is_some_and(is_test_path)
}

fn followed(kind: &RelationKind) -> bool {
    matches!(kind, RelationKind::Calls | RelationKind::References)
}

/// A frontier entry: the entity, the index of the test it started from, and whether the path holds a
/// syntax-only edge.
type Step<'m> = (EntityRef<'m>, usize, bool);

/// Walks forward from the test entities of `model`, `MAX_TEST_HOPS` deep, over calls and references.
/// Sources are ordered by key, so the nearest test named for an entity is stable.
pub fn walk_from_tests(model: &Model) -> TestWalk {
    let mut sources: Vec<EntityRef<'_>> = model.entities().filter(|e| in_tests(*e)).collect();
    sources.sort_by_key(|entity| entity.key().to_string());
    let mut files: Vec<&str> = sources.iter().filter_map(|entity| entity.file()).collect();
    files.sort_unstable();
    files.dedup();
    let mut walk = TestWalk {
        test_entities: sources.len(),
        test_files: files.len(),
        links: HashMap::new(),
    };
    let mut seen: HashSet<EntityId> = sources.iter().map(|e| e.id()).collect();
    let mut frontier: Vec<Step<'_>> = sources
        .iter()
        .enumerate()
        .map(|(index, entity)| (*entity, index, false))
        .collect();
    for hops in 1..=MAX_TEST_HOPS {
        let mut next: Vec<Step<'_>> = Vec::new();
        let mut slots: HashMap<EntityId, usize> = HashMap::new();
        for (from, source, approximate) in &frontier {
            for relation in from.outgoing().filter(|r| followed(r.kind())) {
                let target = relation.to();
                if target.external() || seen.contains(&target.id()) {
                    continue;
                }
                let weak = *approximate || relation.provenance() == Provenance::TreeSitter;
                match slots.get(&target.id()) {
                    // Found again at the same depth: an exact path replaces an approximate one.
                    Some(&slot) if next[slot].2 && !weak => next[slot] = (target, *source, false),
                    Some(_) => {}
                    None => {
                        slots.insert(target.id(), next.len());
                        next.push((target, *source, weak));
                    }
                }
            }
        }
        for (entity, source, approximate) in &next {
            seen.insert(entity.id());
            let test = sources[*source];
            walk.links.insert(
                entity.id(),
                TestLink {
                    test: test.name().to_string(),
                    test_file: test.file().unwrap_or_default().to_string(),
                    hops,
                    approximate: *approximate,
                },
            );
        }
        frontier = next;
    }
    walk
}
