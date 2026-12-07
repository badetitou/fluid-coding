use std::fs;

use fluid_core::{Anchor, plugins::result_shapes::AnnotationSide};

use crate::{ModelIndex, resolve_anchor};

fn index() -> (std::path::PathBuf, ModelIndex) {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    static SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let seq = SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let root =
        std::env::temp_dir().join(format!("fluid-anchor-{nanos}-{}-{seq}", std::process::id()));
    fs::create_dir_all(root.join("src")).expect("src dir");
    fs::write(
        root.join("src/a.ts"),
        "export class Alpha {\n  run(): void { new Beta().go(); }\n}\nexport class Beta {\n  go(): void {}\n}\n",
    )
    .expect("a.ts");
    fs::write(root.join("README.md"), "# readme\n").expect("readme");
    let index = ModelIndex::build(&root).expect("model");
    (root, index)
}

#[test]
fn an_anchor_inside_an_entity_is_resolved_with_the_narrowest_one() {
    let (root, index) = index();
    let anchor = resolve_anchor(index.model(), "src/a.ts", AnnotationSide::New, 2);
    let Anchor::Resolved(note) = anchor else {
        panic!("line 2 is inside Alpha.run: {anchor:?}");
    };
    assert!(note.contains("run"), "{note}");
    fs::remove_dir_all(root).expect("cleanup");
}

#[test]
fn a_missing_file_a_missing_line_and_an_old_side_line_are_not_grounded() {
    let (root, index) = index();
    let model = index.model();
    assert!(matches!(
        resolve_anchor(model, "src/gone.ts", AnnotationSide::New, 1),
        Anchor::Unresolved(note) if note.contains("not in the Model")
    ));
    assert!(matches!(
        resolve_anchor(model, "src/a.ts", AnnotationSide::New, 400),
        Anchor::Unresolved(note) if note.contains("no entity holds")
    ));
    assert!(matches!(
        resolve_anchor(model, "src/a.ts", AnnotationSide::Old, 2),
        Anchor::Unresolved(note) if note.contains("old side")
    ));
    assert!(matches!(
        resolve_anchor(model, "README.md", AnnotationSide::New, 1),
        Anchor::Unresolved(_)
    ));
    fs::remove_dir_all(root).expect("cleanup");
}
