//! Helpers and test executors shared by the integration tests.

#![allow(dead_code)]

use std::path::Path;

use tempfile::TempDir;

/// Copies `bench/acme/` into a fresh temporary `bench/` directory and returns it.
pub fn copy_bench() -> TempDir {
    let temp = tempfile::tempdir().expect("temp dir");
    let source = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("bench")
        .join("acme");
    copy_dir(&source, &temp.path().join("acme"));
    temp
}

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).expect("create dir");
    for entry in std::fs::read_dir(from).expect("read dir") {
        let entry = entry.expect("dir entry");
        let target = to.join(entry.file_name());
        if entry.file_type().expect("file type").is_dir() {
            copy_dir(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), &target).expect("copy file");
        }
    }
}
