use std::path::PathBuf;

use super::*;

/// A scratch `root` with `inside.txt`, and an `outside` directory beside it with `secret.txt`.
fn scratch(name: &str) -> (PathBuf, PathBuf) {
    let base = std::env::temp_dir().join(format!("fluid-acp-fs-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let root = base.join("root");
    let outside = base.join("outside");
    std::fs::create_dir_all(root.join("src")).expect("root");
    std::fs::create_dir_all(&outside).expect("outside");
    std::fs::write(root.join("inside.txt"), "one\ntwo\nthree\n").expect("inside");
    std::fs::write(outside.join("secret.txt"), "secret").expect("secret");
    (root, outside)
}

#[test]
fn a_file_inside_the_workdir_is_read_whole_or_by_lines() {
    let (root, _) = scratch("read");
    let file = root.join("inside.txt");
    assert_eq!(
        read(&root, &file, None, None).as_deref(),
        Ok("one\ntwo\nthree\n")
    );
    assert_eq!(read(&root, &file, Some(2), Some(1)).as_deref(), Ok("two\n"));
    assert_eq!(read(&root, &file, Some(3), None).as_deref(), Ok("three\n"));
}

#[test]
fn a_path_outside_the_workdir_is_refused() {
    let (root, outside) = scratch("outside");
    let secret = outside.join("secret.txt");
    assert!(matches!(
        read(&root, &secret, None, None),
        Err(FsError::Outside(_))
    ));
    assert!(matches!(
        write(&root, Access::EditAndRun, &secret, "x"),
        Err(FsError::Outside(_))
    ));
    assert_eq!(
        std::fs::read_to_string(&secret).as_deref().ok(),
        Some("secret")
    );
}

#[test]
fn dot_dot_cannot_climb_out_of_the_workdir() {
    let (root, _) = scratch("dotdot");
    let sneaky = root
        .join("src")
        .join("..")
        .join("..")
        .join("outside")
        .join("secret.txt");
    assert!(matches!(
        read(&root, &sneaky, None, None),
        Err(FsError::Outside(_))
    ));
    let new_file = root.join("..").join("outside").join("new.txt");
    assert!(matches!(
        write(&root, Access::Edit, &new_file, "x"),
        Err(FsError::Outside(_))
    ));
    assert!(!root.join("..").join("outside").join("new.txt").exists());
}

#[cfg(unix)]
#[test]
fn a_symlink_that_leaves_the_workdir_is_refused() {
    let (root, outside) = scratch("symlink");
    std::os::unix::fs::symlink(&outside, root.join("escape")).expect("directory link");
    std::os::unix::fs::symlink(outside.join("secret.txt"), root.join("peek.txt"))
        .expect("file link");
    std::os::unix::fs::symlink(outside.join("not-yet.txt"), root.join("dangling.txt"))
        .expect("dangling link");
    for path in [
        root.join("escape").join("secret.txt"),
        root.join("peek.txt"),
    ] {
        assert!(
            matches!(read(&root, &path, None, None), Err(FsError::Outside(_))),
            "{path:?}"
        );
        assert!(matches!(
            write(&root, Access::EditAndRun, &path, "x"),
            Err(FsError::Outside(_))
        ));
    }
    let dangling = root.join("dangling.txt");
    assert!(matches!(
        write(&root, Access::EditAndRun, &dangling, "x"),
        Err(FsError::Outside(_))
    ));
    assert!(!outside.join("not-yet.txt").exists());
}

#[test]
fn a_relative_path_is_refused() {
    let (root, _) = scratch("relative");
    assert!(matches!(
        read(&root, std::path::Path::new("inside.txt"), None, None),
        Err(FsError::NotAbsolute(_))
    ));
}

#[test]
fn a_write_is_refused_when_access_is_read_only() {
    let (root, _) = scratch("readonly");
    let file = root.join("inside.txt");
    assert_eq!(
        write(&root, Access::ReadOnly, &file, "x"),
        Err(FsError::ReadOnly)
    );
    assert_eq!(
        std::fs::read_to_string(&file).as_deref().ok(),
        Some("one\ntwo\nthree\n")
    );
}

#[test]
fn a_write_creates_or_replaces_files_inside_the_workdir() {
    let (root, _) = scratch("write");
    let created = root.join("src").join("new.rs");
    assert_eq!(write(&root, Access::Edit, &created, "fn a() {}"), Ok(()));
    assert_eq!(
        std::fs::read_to_string(&created).as_deref().ok(),
        Some("fn a() {}")
    );
    let existing = root.join("inside.txt");
    assert_eq!(write(&root, Access::EditAndRun, &existing, "new"), Ok(()));
    assert_eq!(read(&root, &existing, None, None).as_deref(), Ok("new"));
}
