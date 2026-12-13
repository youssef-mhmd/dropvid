//! Runs in its own test binary because it installs the global subscriber.

use dropvid_engine::logging::{self, LOG_FILE_PREFIX, LogOptions};

#[test]
fn writes_rotating_log_file() {
    let tmp = tempfile::tempdir().unwrap();
    let log_dir = tmp.path().join("logs");

    let guard = logging::init(&log_dir, LogOptions::default()).unwrap();
    tracing::info!("hello from test");
    drop(guard); // flush

    let files: Vec<_> = std::fs::read_dir(&log_dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    assert_eq!(files.len(), 1, "expected one log file, got {files:?}");
    let name = files[0].file_name().unwrap().to_string_lossy().into_owned();
    assert!(
        name.starts_with(LOG_FILE_PREFIX) && name.ends_with(".log"),
        "{name}"
    );
    let contents = std::fs::read_to_string(&files[0]).unwrap();
    assert!(contents.contains("hello from test"), "{contents}");

    // A second init must fail cleanly instead of panicking.
    assert!(logging::init(&log_dir, LogOptions::default()).is_err());
}
