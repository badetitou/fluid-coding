use std::fs;

use crate::ModelIndex;

fn index(name: &str) -> (ModelIndex, std::path::PathBuf) {
    let root = std::env::temp_dir().join(format!("fluid-inspect-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(root.join("src")).expect("src dir");
    fs::write(
        root.join("src/a.ts"),
        "export class Alpha {\n  run(): void { new Beta().go(); }\n}\nexport class Beta {\n  go(): void {}\n}\n",
    )
    .expect("a.ts");
    (ModelIndex::build(&root).expect("model"), root)
}

fn key_of(index: &ModelIndex, name: &str) -> String {
    index
        .model()
        .entities()
        .find(|entity| entity.name() == name && entity.file().is_some())
        .map(|entity| entity.key().to_string())
        .expect("entity")
}

#[test]
fn the_header_names_the_entity_its_containers_and_its_line() {
    let (index, root) = index("header");
    let header = index.inspect_header(&key_of(&index, "go")).expect("header");
    assert_eq!(header.name, "go");
    assert_eq!(header.file.as_deref(), Some("src/a.ts"));
    assert_eq!(header.line, Some(5), "1-based line of the declaration");
    assert_eq!(header.container.last().map(String::as_str), Some("Beta"));
    assert!(index.inspect_header("no:such:key").is_none());
    fs::remove_dir_all(root).expect("cleanup");
}

#[test]
fn edges_are_a_counted_table() {
    let (index, root) = index("edges");
    let data = index.inspect_edges(&key_of(&index, "go")).expect("edges");
    assert_eq!(data["view"], "table");
    assert_eq!(data["columns"].as_array().map(Vec::len), Some(4));
    let rows = data["rows"].as_array().expect("rows");
    assert_eq!(data["shown"], rows.len());
    assert!(data["total"].as_u64().unwrap_or(0) >= data["shown"].as_u64().unwrap_or(0));
    assert!(
        rows.iter()
            .all(|row| row.as_array().map(Vec::len) == Some(4))
    );
    assert!(index.inspect_edges("no:such:key").is_none());
    fs::remove_dir_all(root).expect("cleanup");
}
