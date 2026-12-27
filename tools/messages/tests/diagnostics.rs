//! Exercise the compiled developer tool on a disposable copy of its inputs.
#![forbid(unsafe_code)]
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    process::Command,
    time::{Duration, SystemTime},
};
use tempfile::TempDir;

const BINDING: &str = "remit/cli/messages.rs";
const SOURCE: &str = "remit/cli/messages.graphql";
const SCHEMA: &str = "schemas/explanation.json";
const REMEDY: &str =
    "cargo run --locked --manifest-path tools/messages/Cargo.toml -- --root DIRECTORY generate";

struct Project(TempDir);

impl Project {
    fn new() -> Self {
        let checkout = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let project = Self(TempDir::new().unwrap());
        for dir in ["remit/cli", "schemas"] {
            fs::create_dir_all(project.path(dir)).unwrap();
        }
        for name in [SOURCE, BINDING] {
            fs::copy(checkout.join(name), project.path(name)).unwrap();
        }
        for entry in fs::read_dir(checkout.join("schemas")).unwrap() {
            let entry = entry.unwrap();
            if entry.path().extension().is_some_and(|ext| ext == "json") {
                fs::copy(
                    entry.path(),
                    project.path("schemas").join(entry.file_name()),
                )
                .unwrap();
            }
        }
        project
    }

    fn path(&self, name: &str) -> PathBuf {
        self.0.path().join(name)
    }

    fn files(&self) -> BTreeMap<PathBuf, (Vec<u8>, SystemTime)> {
        let mut files = BTreeMap::new();
        for dir in ["schemas", "remit/cli"] {
            let path = self.path(dir);
            if !path.try_exists().unwrap() {
                continue;
            }
            for entry in fs::read_dir(path).unwrap() {
                let path = entry.unwrap().path();
                let modified = fs::metadata(&path).unwrap().modified().unwrap();
                files.insert(path.clone(), (fs::read(path).unwrap(), modified));
            }
        }
        files
    }

    fn invoke(&self, mode: &str, error: Option<&str>) -> String {
        let before = (mode == "check").then(|| self.files());
        let result = Command::new(env!("CARGO_BIN_EXE_remit-messages"))
            .current_dir(self.0.path())
            .arg("--root")
            .arg(self.0.path())
            .arg(mode)
            .output()
            .unwrap();
        let message = String::from_utf8(result.stderr).unwrap();
        assert_eq!(
            result.status.code(),
            Some(i32::from(error.is_some())),
            "{message}"
        );
        assert!(result.stdout.is_empty());
        if let Some(expected) = error {
            assert!(message.contains(expected), "{message}");
            assert!(
                !message.contains(&*self.0.path().to_string_lossy()),
                "{message}"
            );
        }
        if let Some(before) = before {
            assert_eq!(before, self.files());
        }
        message
    }
}

#[test]
fn malformed_command_does_not_write() {
    let project = Project::new();
    fs::write(project.path(BINDING), b"stale").unwrap();
    let before = project.files();
    let result = Command::new(env!("CARGO_BIN_EXE_remit-messages"))
        .current_dir(project.0.path())
        .arg("--root")
        .arg(project.0.path())
        .args(["generate", "extra"])
        .output()
        .unwrap();
    assert_eq!(result.status.code(), Some(1));
    assert!(String::from_utf8(result.stderr).unwrap().contains("Usage:"));
    assert_eq!(before, project.files());
}

#[test]
fn missing_schema() {
    let project = Project::new();
    fs::remove_file(project.path(SCHEMA)).unwrap();
    let error = project.invoke("check", Some(&format!("Missing generated file: {SCHEMA}")));
    assert!(error.contains(REMEDY));
    assert!(!error.contains("Cargo.toml -- generate"));
}

#[test]
fn missing_directory() {
    let project = Project::new();
    let original = project.files();
    fs::rename(project.path("schemas"), project.path("original")).unwrap();
    let error = project.invoke("check", Some("Missing generated file: schemas/"));
    assert!(error.contains(REMEDY));
    assert!(!error.contains("Cargo.toml -- generate"));
    assert!(!project.path("schemas").try_exists().unwrap());
    project.invoke("generate", None);
    for (path, (bytes, _)) in original {
        assert_eq!(fs::read(path).unwrap(), bytes);
    }
    project.invoke("check", None);
}

#[test]
fn stale_binding() {
    let project = Project::new();
    fs::write(project.path(BINDING), b"stale").unwrap();
    let error = project.invoke("check", Some(&format!("Stale generated file: {BINDING}")));
    assert!(error.contains(REMEDY));
    assert!(!error.contains("Cargo.toml -- generate"));
}

#[test]
fn unexpected_schema() {
    let project = Project::new();
    fs::write(project.path("schemas/obsolete.json"), b"{}").unwrap();
    project.invoke("check", Some("Unexpected schema: schemas/obsolete.json"));
}

#[test]
fn unreadable_schema() {
    let project = Project::new();
    fs::write(project.path(SCHEMA), [0xff]).unwrap();
    let error = project.invoke("check", Some(&format!("Cannot read {SCHEMA}: ")));
    assert!(!error.contains("cargo run --locked"));
}

#[test]
fn missing_declaration() {
    let project = Project::new();
    fs::remove_file(project.path(SOURCE)).unwrap();
    let error = project.invoke("check", Some(&format!("Cannot read {SOURCE}: ")));
    assert!(!error.contains("cargo run --locked"));
}

#[test]
fn failed_write() {
    let project = Project::new();
    let file = project.path(BINDING);
    fs::remove_file(&file).unwrap();
    fs::create_dir(file).unwrap();
    project.invoke("generate", Some(&format!("Cannot write {BINDING}: ")));
}

#[test]
fn clean_check_does_not_rewrite_identical_files() {
    let project = Project::new();
    // A fresh timestamp could mask an identical rewrite on coarse filesystems.
    for path in project.files().keys() {
        fs::File::options()
            .write(true)
            .open(path)
            .unwrap()
            .set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(946_684_800))
            .unwrap();
    }
    project.invoke("check", None);
}

#[test]
fn regeneration_matches_checkout() {
    let project = Project::new();
    let original = project.files();
    fs::remove_file(project.path(SCHEMA)).unwrap();
    fs::write(project.path(BINDING), b"stale").unwrap();
    project.invoke("generate", None);
    for (path, (bytes, _)) in original {
        assert_eq!(fs::read(path).unwrap(), bytes);
    }
    project.invoke("check", None);
}
