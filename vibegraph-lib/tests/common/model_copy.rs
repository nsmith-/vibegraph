//! Scratch copies of the UFO models committed under `validation/ufo`, for the tests that
//! edit one. Included by path into the library's own tests, so it uses nothing of the
//! crate.

use std::path::Path;

/// Copies the files of the committed model directory `name` into `into`, which exists.
/// Subdirectories are left out.
pub fn copy_model(name: &str, into: &Path) {
    let from = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../validation/ufo")
        .join(name);
    let entries = std::fs::read_dir(&from).unwrap_or_else(|e| panic!("{}: {e}", from.display()));
    for entry in entries {
        let path = entry.unwrap().path();
        if path.is_file() {
            std::fs::copy(&path, into.join(path.file_name().unwrap())).unwrap();
        }
    }
}

/// Appends `tail` on a line of its own to `file` of the model copied into `dir`.
pub fn append(dir: &Path, file: &str, tail: &str) {
    let path = dir.join(file);
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{file}: {e}"));
    std::fs::write(&path, format!("{text}\n{tail}\n")).unwrap();
}

/// Replaces `from`, which `file` of the model copied into `dir` holds exactly once.
pub fn replace_once(dir: &Path, file: &str, from: &str, to: &str) {
    let path = dir.join(file);
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{file}: {e}"));
    assert_eq!(text.matches(from).count(), 1, "{file}: `{from}`");
    std::fs::write(&path, text.replacen(from, to, 1)).unwrap();
}
