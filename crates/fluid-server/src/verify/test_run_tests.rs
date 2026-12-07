use std::time::Duration;

use fluid_core::TestRun;

use super::{argv, run_tests};

fn sh(script: &str) -> Vec<String> {
    vec!["sh".into(), "-c".into(), script.into()]
}

fn dir() -> std::path::PathBuf {
    std::env::temp_dir()
}

#[test]
fn the_tests_token_is_replaced_by_one_argument_per_file() {
    let command = vec!["run".to_string(), "{tests}".into(), "--x".into()];
    assert_eq!(
        argv(&command, &["a_test.sh".into(), "b_test.sh".into()]),
        ["run", "./a_test.sh", "./b_test.sh", "--x"]
    );
    assert_eq!(argv(&command, &[]), ["run", "--x"]);
    assert_eq!(argv(&command, &["-rf_test.sh".into()])[1], "./-rf_test.sh");
}

#[tokio::test]
async fn exit_codes_map_to_pass_fail_and_infrastructure() {
    let wait = Duration::from_secs(20);
    assert_eq!(
        run_tests(&sh("exit 0"), &dir(), &[], wait).await.0,
        TestRun::Passed
    );
    let failed = run_tests(&sh("echo boom >&2; exit 1"), &dir(), &[], wait).await;
    assert_eq!(failed.0, TestRun::Failed);
    assert!(failed.1.contains("boom"), "{}", failed.1);
    assert!(matches!(
        run_tests(&sh("exit 127"), &dir(), &[], wait).await.0,
        TestRun::Infra(_)
    ));
    let missing = vec!["/definitely/not/a/program".to_string()];
    assert!(matches!(
        run_tests(&missing, &dir(), &[], wait).await.0,
        TestRun::Infra(_)
    ));
    assert!(matches!(
        run_tests(&[], &dir(), &[], wait).await.0,
        TestRun::Infra(_)
    ));
}

#[tokio::test]
async fn a_hung_command_times_out_and_its_children_are_ended() {
    let marker = dir().join(format!("fluid-verify-hang-{}", std::process::id()));
    let script = format!("(sleep 1; touch {}) & sleep 30", marker.display());
    let started = std::time::Instant::now();
    let (run, _) = run_tests(&sh(&script), &dir(), &[], Duration::from_millis(300)).await;
    assert_eq!(run, TestRun::Timeout);
    assert!(started.elapsed() < Duration::from_secs(10));
    tokio::time::sleep(Duration::from_secs(2)).await;
    assert!(!marker.exists());
}

#[tokio::test]
async fn the_server_environment_does_not_reach_the_command() {
    // SAFETY: a variable name no other test reads.
    unsafe { std::env::set_var("FLUID_VERIFY_SECRET_PROBE", "leak") };
    let (run, _) = run_tests(
        &sh("test -z \"$FLUID_VERIFY_SECRET_PROBE\""),
        &dir(),
        &[],
        Duration::from_secs(20),
    )
    .await;
    assert_eq!(run, TestRun::Passed);
}
