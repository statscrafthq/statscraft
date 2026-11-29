//! What the test files of the command line share: the temporary working folder, the path of a
//! fixture and the parts of a written workbook.

use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::Command;

/// A temporary working folder, removed when it is dropped. Its name holds the name of the test
/// file that made it, the tag and the process id, so the files of this one test binary never
/// share a folder.
pub struct Workdir(pub PathBuf);

impl Workdir {
    #[track_caller]
    pub fn new(tag: &str) -> Self {
        let caller = Path::new(std::panic::Location::caller().file())
            .file_stem()
            .unwrap()
            .to_string_lossy()
            .into_owned();
        let dir =
            std::env::temp_dir().join(format!("statscraft-{caller}-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }

    /// Where `live::endpoint_file()` points for a command line run with XDG_RUNTIME_DIR set to
    /// `runtime` in this folder.
    pub fn endpoint(&self) -> PathBuf {
        self.0.join("runtime/statscraft/gui.json")
    }

    /// Runs the command line here; returns success and its one line of JSON.
    pub fn run_json(&self, args: &[&str]) -> (bool, Value) {
        let out = Command::new(env!("CARGO_BIN_EXE_statscraft"))
            .args(args)
            .current_dir(&self.0)
            .output()
            .unwrap();
        let stdout = String::from_utf8(out.stdout).unwrap();
        assert_eq!(stdout.lines().count(), 1, "one line of JSON: {stdout}");
        (out.status.success(), serde_json::from_str(&stdout).unwrap())
    }
}

impl Drop for Workdir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// The path of a file in tests/fixtures.
pub fn fixture(name: &str) -> String {
    format!("{}/../../tests/fixtures/{name}", env!("CARGO_MANIFEST_DIR"))
}

/// The parts of a workbook, without docProps/core.xml, which holds the time it was written.
pub fn workbook_parts(path: &Path) -> Vec<(String, String)> {
    use std::io::Read;
    let mut zip = zip::ZipArchive::new(std::fs::File::open(path).unwrap()).unwrap();
    let mut parts = Vec::new();
    for i in 0..zip.len() {
        let mut file = zip.by_index(i).unwrap();
        let mut text = String::new();
        file.read_to_string(&mut text).unwrap();
        let name = file.name().unwrap().to_string();
        if name != "docProps/core.xml" {
            parts.push((name, text));
        }
    }
    parts
}
