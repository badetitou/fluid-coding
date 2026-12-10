use std::fs;

use fluid_core::{TagAssignment, TagDefinitions};

use super::*;

struct TempRoot(PathBuf);

impl TempRoot {
    fn new(tag: &str) -> Self {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let path =
            std::env::temp_dir().join(format!("fluid-tags-{tag}-{}-{nanos}", std::process::id()));
        fs::create_dir_all(&path).expect("temp root");
        Self(path)
    }
}

impl Drop for TempRoot {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn a_missing_file_is_the_empty_definitions() {
    let root = TempRoot::new("missing");
    assert_eq!(
        read_tag_definitions(&root.0).unwrap(),
        TagDefinitions::default()
    );
}

#[test]
fn definitions_round_trip_and_leave_no_temp_file() {
    let root = TempRoot::new("roundtrip");
    let mut defs = TagDefinitions::default();
    defs.assignments.push(TagAssignment {
        tag_id: "t".into(),
        entity: "e".into(),
    });
    write_tag_definitions(&root.0, &defs).unwrap();
    assert_eq!(read_tag_definitions(&root.0).unwrap(), defs);
    let names: Vec<_> = fs::read_dir(root.0.join(".fluid"))
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    assert_eq!(names, ["tags.json"]);
}

#[test]
fn a_broken_or_newer_file_is_a_typed_error_and_is_left_alone() {
    let root = TempRoot::new("broken");
    let path = tags_path(&root.0);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path, "{ not json").unwrap();
    let error = read_tag_definitions(&root.0).unwrap_err();
    assert_eq!(error.code(), "tags_file_invalid");
    assert_eq!(fs::read_to_string(&path).unwrap(), "{ not json");
    fs::write(&path, r#"{"version": 99}"#).unwrap();
    assert_eq!(
        read_tag_definitions(&root.0).unwrap_err().code(),
        "tags_file_unsupported"
    );
}

#[test]
fn the_provider_cache_survives_a_round_trip_and_ignores_garbage() {
    let root = TempRoot::new("cache");
    assert!(read_provider_cache(&root.0).is_empty());
    let mut cache = BTreeMap::new();
    cache.insert(
        "p".to_string(),
        CachedProvider {
            computed_at: Some(5),
            error: Some("boom".into()),
            ..CachedProvider::default()
        },
    );
    write_provider_cache(&root.0, &cache).unwrap();
    assert_eq!(read_provider_cache(&root.0), cache);
    fs::write(cache_path(&root.0), "nope").unwrap();
    assert!(read_provider_cache(&root.0).is_empty());
}
