//! Server-side classification of source files: architecture code, tests, or build scripts.
//! Pure path logic; the client only toggles the visibility of non-source roles.

use serde::{Deserialize, Serialize};

/// What a file is for. `Source` is the default and is omitted on the wire.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "kebab-case")]
pub enum EntityRole {
    #[default]
    Source,
    Test,
    BuildScript,
}

impl EntityRole {
    pub fn is_source(&self) -> bool {
        matches!(self, Self::Source)
    }
}

const TEST_DIRS: [&str; 5] = ["tests", "test", "__tests__", "__mocks__", "fixtures"];
const BUILD_DIRS: [&str; 2] = ["scripts", "build-scripts"];
const BUILD_FILES: [&str; 8] = [
    "build.rs",
    "build.gradle",
    "vite.config.ts",
    "vitest.config.ts",
    "webpack.config.js",
    "rollup.config.js",
    "eslint.config.js",
    "tsup.config.ts",
];

/// Classify a slash-separated path. Matching is on whole segments, never substrings.
pub fn classify_role(path: &str) -> EntityRole {
    let segments: Vec<&str> = path.split('/').collect();
    let Some((file, dirs)) = segments.split_last() else {
        return EntityRole::Source;
    };
    if dirs.iter().any(|dir| TEST_DIRS.contains(dir)) || is_test_file(file) {
        return EntityRole::Test;
    }
    if dirs.iter().any(|dir| BUILD_DIRS.contains(dir)) || is_build_file(file) {
        return EntityRole::BuildScript;
    }
    EntityRole::Source
}

fn is_test_file(file: &str) -> bool {
    let stem = file.rsplit_once('.').map_or(file, |(stem, _)| stem);
    stem.ends_with(".test")
        || stem.ends_with(".spec")
        || stem.ends_with("_test")
        || stem.ends_with("_tests")
        || stem.starts_with("test_")
        || stem.ends_with("Test")
        || stem.ends_with("Tests")
}

fn is_build_file(file: &str) -> bool {
    BUILD_FILES.contains(&file) || file.contains(".config.")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_tests_scripts_and_source() {
        for path in [
            "repo/apps/web/src/lib/tasks.test.ts",
            "repo/packages/contracts/src/a.spec.ts",
            "repo/crates/x/tests/real_project.rs",
            "repo/crates/x/src/session_traces_tests.rs",
            "repo/src/FooTest.java",
            "repo/tests/test_a.py",
        ] {
            assert_eq!(classify_role(path), EntityRole::Test, "{path}");
        }
        for path in [
            "repo/scripts/bundle.mjs",
            "repo/crates/x/build.rs",
            "repo/apps/web/vite.config.ts",
            "repo/apps/web/src/tailwind.config.js",
            "repo/crates/x/jest.config.cjs",
        ] {
            assert_eq!(classify_role(path), EntityRole::BuildScript, "{path}");
        }
        for path in [
            "repo/crates/x/src/lib.rs",
            "repo/apps/web/src/lib/contest.ts",
            "repo/src/Latest.java",
            "repo/apps/web/src/testing_utils.ts",
            "repo/apps/web/src/configure.ts",
        ] {
            assert_eq!(classify_role(path), EntityRole::Source, "{path}");
        }
    }
}
