//! Exercise the native writer from an isolated operator directory.
#![forbid(unsafe_code)]
use serde_json::Value;
use std::os::unix::fs::PermissionsExt;
use std::{
    fs,
    path::Path,
    process::{Command, Output},
};

fn call(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_remit"))
        .current_dir(dir)
        .env_clear()
        .env("HOME", dir)
        .env("XDG_STATE_HOME", dir.join("state"))
        .args(args)
        .output()
        .unwrap()
}

fn lines(bytes: &[u8]) -> Vec<Value> {
    std::str::from_utf8(bytes)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

#[test]
fn native_run_and_private_decision_are_distinct() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::create_dir(root.join("evidence")).unwrap();
    for file in ["request.json", "trust.json", "evidence/snapshot.json"] {
        fs::copy(Path::new("examples/offline").join(file), root.join(file)).unwrap();
    }
    let args = [
        "evaluate",
        "request.json",
        "--trust",
        "trust.json",
        "--evidence",
        "evidence",
        "--out",
        "decision.json",
    ];
    let out = call(root, &args);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let rows = lines(&out.stdout);
    assert_eq!(rows[0]["_schema"]["id"], "parley-vous.run.bootstrap");
    let result = rows
        .iter()
        .find(|r| r["_schema"]["id"] == "remit.evaluation")
        .unwrap();
    assert_eq!(result["judgment"], "Authorized");
    let private: Value =
        serde_json::from_slice(&fs::read(root.join("decision.json")).unwrap()).unwrap();
    assert_eq!(private["_schema"]["id"], "remit.decision");
    assert_eq!(result["id"], private["id"]);
    let history_file = rows[0]["paths"]["receipt"].as_str().unwrap();
    let decoded = parley_vous::read::read_receipt_file(
        &parley_vous::NativeFilesystem::default(),
        &parley_vous::NativeEnvironment,
        history_file,
        &parley_vous::read::ReadOptions::default(),
    )
    .unwrap();
    assert_eq!(decoded.defects.len(), 0);
    assert!(decoded.records.iter().all(|r| r.violations.is_empty()));
    let receipt = fs::read(history_file).unwrap();
    assert_eq!(
        fs::metadata(root.join("decision.json"))
            .unwrap()
            .permissions()
            .mode()
            & 0o077,
        0
    );
    let refused = call(
        root,
        &[
            "verify",
            history_file,
            "--trust",
            "trust.json",
            "--evidence",
            "evidence",
        ],
    );
    assert_eq!(refused.status.code(), Some(1));
    for records in [&out.stdout, &receipt] {
        for line in lines(records) {
            assert!(line.get("request_json").is_none());
            assert!(line.get("canonical").is_none());
        }
    }
    let history = lines(&receipt);
    assert!(history.iter().any(|line| line == result));
    assert_eq!(history.last().unwrap()["event"], "end");
    let replay = call(
        root,
        &[
            "verify",
            "decision.json",
            "--trust",
            "trust.json",
            "--evidence",
            "evidence",
        ],
    );
    assert!(replay.status.success());
    assert!(
        lines(&replay.stdout)
            .iter()
            .any(|r| r["verified"] == true && r["id"] == private["id"])
    );
}

#[test]
fn dry_run_and_collision_preserve_operator_files() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let inputs = Path::new("examples/offline").canonicalize().unwrap();
    let input = inputs.join("request.json");
    let trust = inputs.join("trust.json");
    let evidence = inputs.join("evidence");
    let mut args = vec![
        "evaluate",
        input.to_str().unwrap(),
        "--trust",
        trust.to_str().unwrap(),
        "--evidence",
        evidence.to_str().unwrap(),
        "--out",
        "saved",
        "--dry-run",
    ];
    let preview = call(root, &args);
    assert!(preview.status.success());
    assert_eq!(lines(&preview.stdout)[0]["dry_run"], true);
    assert!(!root.join("saved").exists());
    args.pop();
    fs::write(root.join("saved"), "keep").unwrap();
    let refused = call(root, &args);
    assert_eq!(refused.status.code(), Some(1));
    assert_eq!(fs::read(root.join("saved")).unwrap(), b"keep");
}

#[test]
fn discovery_declares_a_generated_projection() {
    let dir = tempfile::tempdir().unwrap();
    let out = call(dir.path(), &["explain", "--help"]);
    assert!(out.status.success());
    let events = lines(&out.stdout);
    assert_eq!(events[0]["_schema"]["id"], "parley-vous.run.bootstrap");
    assert!(
        events
            .iter()
            .any(|event| event["id"] == "remit.explanation")
    );
}
