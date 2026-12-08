//! Which repository paths are test code: a path rule of our own, because Structure's `test` layer is
//! empty for Java and Pharo. Used to tell the tests an agent wrote from the code it changed.

/// Whether a repository-relative path (`/` separated) is test code: a directory named test, tests,
/// testing, spec, specs, __tests__ or ending in -Test/-Tests (not under src/main), or a test-like name.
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

#[cfg(test)]
mod tests {
    use super::is_test_path;

    #[test]
    fn the_path_rule_recognises_the_usual_test_files() {
        for path in [
            "crates/x/src/foo_tests.rs",
            "app/FooIT.java",
            "app/FooITCase.java",
            "app/FooTestCase.java",
            "app/FooSpec.scala",
            "lib/testing/helpers.ts",
            "src/test/java/a/FooTest.java",
            "web/a.spec.ts",
            "web/a.test.tsx",
            "pkg/tests/x.py",
            "pkg/test_x.py",
            "pkg/x_test.go",
            "Moose-Tests/MooseModelTest.class.st",
            "src/__tests__/a.ts",
        ] {
            assert!(is_test_path(path), "{path}");
        }
        for path in [
            "src/price.ts",
            "src/Latest.java",
            "src/contest/a.rs",
            "Test.java",
            "spring-boot-test/src/main/java/a/Support.java",
            "spring-boot-test/src/main/java/a/test/Support.java",
            "src/EDIT.java",
            "IT.java",
            "Spec.rb",
        ] {
            assert!(!is_test_path(path), "{path}");
        }
    }
}
