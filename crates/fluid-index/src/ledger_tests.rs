use super::*;
use fluid_core::{FeedbackEntry, Verdict};
use std::{
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

static SEQ: AtomicU64 = AtomicU64::new(0);

fn temp_dir() -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or_default();
    let dir = std::env::temp_dir().join(format!(
        "fluid-ledger-{nanos}-{}-{}",
        std::process::id(),
        SEQ.fetch_add(1, Ordering::Relaxed)
    ));
    fs::create_dir_all(&dir).expect("temp dir");
    dir
}

fn sample() -> StoredLedger {
    let mut ledger = StoredLedger::empty();
    ledger.revision = 2;
    ledger.blind_first = true;
    ledger.entries.insert(
        "f1".into(),
        FeedbackEntry {
            finding_id: "f1".into(),
            rule: "a.r".into(),
            repeat_key: "k".into(),
            verdict: Verdict::NotUseful,
            at: "2026-12-07T09:00:00Z".into(),
        },
    );
    ledger
}

#[test]
fn no_file_is_an_empty_ledger_and_a_save_round_trips() {
    let root = temp_dir();
    let loaded = load(&root, 1).expect("loads");
    assert_eq!(loaded.ledger, StoredLedger::empty());
    assert!(!loaded.recovered);
    save(&root, &sample()).expect("saves");
    assert_eq!(load(&root, 1).expect("reloads").ledger, sample());
    let entries = fs::read_dir(root.join(".fluid-coding/ledger"))
        .expect("dir")
        .count();
    assert_eq!(entries, 1, "no temp file is left behind");
}

#[test]
fn an_unreadable_file_is_set_aside_and_a_newer_one_is_refused() {
    let root = temp_dir();
    let path = ledger_file(&root);
    fs::create_dir_all(path.parent().expect("dir")).expect("dir");
    fs::write(&path, "not json").expect("write");
    let loaded = load(&root, 42).expect("recovers");
    assert!(loaded.recovered);
    assert!(path.with_file_name("feedback.json.corrupt-42").exists());

    fs::write(&path, r#"{"version":9,"revision":0,"entries":{}}"#).expect("write");
    assert!(matches!(
        load(&root, 43),
        Err(LedgerError::Unsupported { version: 9, .. })
    ));
    assert!(path.exists(), "a newer file is left alone");
}

#[test]
fn a_second_set_aside_never_overwrites_the_first() {
    let root = temp_dir();
    let path = ledger_file(&root);
    fs::create_dir_all(path.parent().expect("dir")).expect("dir");
    fs::write(&path, "first").expect("write");
    load(&root, 7).expect("recovers");
    fs::write(&path, "second").expect("write");
    load(&root, 7).expect("recovers again");
    let first = fs::read_to_string(path.with_file_name("feedback.json.corrupt-7")).expect("first");
    let second =
        fs::read_to_string(path.with_file_name("feedback.json.corrupt-7-1")).expect("second");
    assert_eq!((first.as_str(), second.as_str()), ("first", "second"));
}
