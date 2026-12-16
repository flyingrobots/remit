//! Exercise the installed interface through a real child process.
#![forbid(unsafe_code)]
use serde_json::Value;
use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
};
use tempfile::TempDir;

const CLI: &str = env!("CARGO_BIN_EXE_remit");

fn run(args: &[&str]) -> Output {
    Command::new(CLI).args(args).output().unwrap()
}

fn success(out: &Output) -> &[u8] {
    assert!(
        out.status.success(),
        "{:?}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(out.stderr, b"");
    &out.stdout
}

fn schemas() -> Vec<Value> {
    let result = run(&["--schema"]);
    let lines = std::str::from_utf8(success(&result)).unwrap();
    let docs: Vec<Value> = lines
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(docs.len(), 6, "all machine message types");
    docs
}

fn validate(line: &[u8], docs: &[Value]) -> Value {
    let value: Value = serde_json::from_slice(line).unwrap();
    let meta = &value["_schema"];
    let doc = docs
        .iter()
        .find(|s| s["id"] == meta["id"] && s["version"] == meta["version"])
        .expect("published schema");
    let schema = &doc["schema"];
    let validator = jsonschema::validator_for(schema).unwrap();
    validator.validate(&value).unwrap();
    value
}

fn one(bytes: &[u8]) -> Value {
    let line = std::str::from_utf8(bytes).unwrap();
    assert!(line.ends_with('\n'));
    assert_eq!(line.lines().count(), 1);
    validate(bytes, &schemas())
}

struct Case {
    dir: TempDir,
    record: PathBuf,
}

impl Case {
    fn setup() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let record = dir.path().join("saved decision.json");
        fs::create_dir(dir.path().join("evidence")).unwrap();
        for name in ["request.json", "trust.json", "evidence/snapshot.json"] {
            fs::copy(
                Path::new("examples/offline").join(name),
                dir.path().join(name),
            )
            .unwrap();
        }
        Self { dir, record }
    }
    fn invoke(&self, command: &str, input: &str) -> Output {
        Command::new(CLI)
            .current_dir(self.dir.path())
            .args([
                command,
                input,
                "--evidence",
                "evidence",
                "--trust",
                "trust.json",
            ])
            .output()
            .unwrap()
    }
    fn save(&self) {
        let decision = self.invoke("evaluate", "request.json");
        fs::write(&self.record, success(&decision)).unwrap();
    }
    fn update(&self, field: &str, substitute: &str) {
        let mut record: Value = serde_json::from_slice(&fs::read(&self.record).unwrap()).unwrap();
        record[field] = Value::from(substitute);
        fs::write(&self.record, record.to_string()).unwrap();
    }
}

#[test]
fn schemas_describe_themselves() {
    let docs = schemas();
    for doc in &docs {
        let valid = validate(&serde_json::to_vec(doc).unwrap(), &docs);
        assert_eq!(valid["event"], "schema");
        let schema = &doc["schema"];
        let validator = jsonschema::validator_for(schema).unwrap();
        assert!(!validator.is_valid(&serde_json::json!({})));
    }
}

#[test]
fn help_lists_success_and_error_schemas() {
    let docs = schemas();
    for (name, id) in [
        ("evaluate", "remit.decision"),
        ("verify", "remit.verification"),
        ("explain", "remit.explanation"),
    ] {
        let out = run(&[name, "--help"]);
        let rows: Vec<Value> = std::str::from_utf8(success(&out))
            .unwrap()
            .lines()
            .map(|line| validate(line.as_bytes(), &docs))
            .collect();
        let header = rows.first().unwrap();
        assert_eq!(header["event"], "help");
        assert_eq!(header["command"], name);
        assert!(rows.iter().any(|d| d["id"] == id));
        assert!(rows.iter().any(|d| d["id"] == "remit.error"));
    }
}

#[test]
fn help_has_no_side_effects() {
    let out = run(&["--help"]);
    let first = std::str::from_utf8(success(&out))
        .unwrap()
        .lines()
        .next()
        .unwrap();
    assert_eq!(validate(first.as_bytes(), &schemas())["command"], "remit");
}

#[test]
fn trusted_operator_can_save_verified_bytes() {
    let case = Case::setup();
    case.save();
    let original = one(&fs::read(&case.record).unwrap());
    assert_eq!(original["judgment"], "Authorized");
    assert_eq!(
        original["id"],
        include_str!("../../tests/root.hex").lines().nth(1).unwrap()
    );
    let check = case.invoke("verify", "saved decision.json");
    let verified = one(success(&check));
    assert_eq!(verified["event"], "verification");
    assert_eq!(verified["id"], original["id"]);
    assert_eq!(verified["verified"], true);
    assert_eq!(verified["judgment"], "Authorized");
    assert!(verified.get("canonical").is_none());
}

#[test]
fn explain_uses_only_permitted_projection() {
    let case = Case::setup();
    case.save();
    let out = case.invoke("explain", "saved decision.json");
    let data = one(success(&out));
    assert_eq!(data["projection"], "Authorized");
    assert_eq!(data.as_object().unwrap().len(), 3);
}

#[test]
fn no_trust_no_existence_oracle() {
    let first = run(&["explain", "absent"]);
    let other = run(&["explain", "examples/offline/request.json"]);
    assert_eq!(success(&first), success(&other));
    assert_eq!(one(&first.stdout)["projection"], "WITHHELD");
}

#[test]
fn claimed_judgment_is_never_disclosed() {
    let case = Case::setup();
    case.save();
    case.update("judgment", "Denied");
    let out = case.invoke("explain", "saved decision.json");
    let absent = case.invoke("explain", "no-such-file");
    assert_eq!(success(&out), success(&absent));
    assert_eq!(one(&out.stdout)["projection"], "WITHHELD");
}

fn failure(output: &Output, status: i32, code: &str) {
    assert_eq!(output.status.code(), Some(status));
    assert_eq!(output.stdout, b"");
    let err = one(&output.stderr);
    assert_eq!(err["event"], "error");
    assert_eq!(err["code"], code);
    assert!(!String::from_utf8_lossy(&output.stderr).contains("PRIVATE"));
}

#[test]
fn a_single_changed_receipt_fails_verification() {
    let case = Case::setup();
    case.save();
    case.update("canonical", "PRIVATE");
    failure(
        &case.invoke("verify", "saved decision.json"),
        1,
        "receipt_mismatch",
    );
}

#[test]
fn a_later_snapshot_cannot_replace_the_original() {
    let case = Case::setup();
    case.save();
    fs::write(case.dir.path().join("evidence/snapshot.json"), "PRIVATE").unwrap();
    failure(
        &case.invoke("verify", "saved decision.json"),
        1,
        "input_mismatch",
    );
}

#[test]
fn unreadable_input_is_an_error() {
    let case = Case::setup();
    failure(&case.invoke("evaluate", "PRIVATE"), 1, "read");
}

#[test]
fn bounded_file_reader() {
    let case = Case::setup();
    fs::write(&case.record, vec![0; remit::limits::RECEIPT + 1]).unwrap();
    failure(
        &case.invoke("verify", "saved decision.json"),
        1,
        "oversized",
    );
}

#[test]
fn no_implicit_local_trust() {
    let out = run(&[
        "evaluate",
        "examples/offline/request.json",
        "--evidence",
        "examples/offline/evidence",
    ]);
    failure(&out, 2, "usage");
}

#[test]
fn duplicate_trust_option_fails() {
    let out = run(&[
        "verify",
        "receipt",
        "--trust",
        "a",
        "--trust",
        "b",
        "--evidence",
        "evidence",
    ]);
    failure(&out, 2, "usage");
}

#[test]
fn human_switch_and_alias() {
    let args = [
        "evaluate",
        "examples/offline/request.json",
        "--evidence",
        "examples/offline/evidence",
        "--trust",
        "examples/offline/trust.json",
    ];
    let out = run(&[&args[..], &["--human"]].concat());
    let alias = run(&[&["--humanize"], &args[..]].concat());
    assert_eq!(success(&out), success(&alias));
    let prose = std::str::from_utf8(&out.stdout).unwrap();
    assert!(prose.contains("Authorized"));
    assert!(!prose.contains("request_json"));
}

#[test]
fn root_help_includes_the_published_contracts() {
    let out = run(&["--help"]);
    let docs = schemas();
    let mut lines = std::str::from_utf8(success(&out)).unwrap().lines();
    let first = validate(lines.next().unwrap().as_bytes(), &docs);
    assert_eq!(first["command"], "remit");
    let rest: Vec<_> = lines.map(|s| validate(s.as_bytes(), &docs)).collect();
    assert_eq!(rest, docs);
}

#[test]
fn observer_can_learn_only_occurrence() {
    let case = Case::setup();
    case.save();
    case.policy("Occurrence");
    let answer = case.invoke("explain", "saved decision.json");
    assert_eq!(one(success(&answer))["projection"], "Reported");
}

#[test]
fn restricted_is_identical_to_missing() {
    let case = Case::setup();
    case.save();
    case.policy("Restricted");
    let answer = case.invoke("explain", "saved decision.json");
    let absent = case.invoke("explain", "absent");
    assert_eq!(success(&answer), success(&absent));
    assert_eq!(one(success(&answer))["projection"], "WITHHELD");
}

impl Case {
    fn policy(&self, projection: &str) {
        let path = self.dir.path().join("trust.json");
        let mut trust: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        trust["projection"] = Value::from(projection);
        fs::write(&path, trust.to_string()).unwrap();
    }
}

use proptest::prelude::*;
proptest! {
    #![proptest_config(ProptestConfig { cases: 16, failure_persistence: None,
        rng_seed: proptest::test_runner::RngSeed::Fixed(30), ..ProptestConfig::default() })]
    #[test]
    fn arbitrary_short_file_cannot_establish_a_record(bytes in proptest::collection::vec(any::<u8>(),0..512)) {
        let case=Case::setup();
        fs::write(&case.record,bytes).unwrap();
        let check=case.invoke("verify","saved decision.json");
        prop_assert_eq!(check.status.code(),Some(1));
        let answer=case.invoke("explain","saved decision.json");
        let data=one(success(&answer));prop_assert_eq!(data["projection"].as_str(), Some("WITHHELD"));
    }

    #[test]
    fn unknown_options_never_select_an_operation(flag in "--unknown-[a-z]{0,16}"){
        let out=run(&["explain","absent",&flag]);
        failure(&out,2,"usage");
    }
}

#[test]
fn exact_byte_limit_accepts_a_valid_document_only_through_the_cap() {
    let case = Case::setup();
    case.save();
    let mut data = fs::read(&case.record).unwrap();
    data.resize(remit::limits::RECEIPT, b' ');
    fs::write(&case.record, &data).unwrap();
    let at_limit = case.invoke("verify", "saved decision.json");
    assert_eq!(one(success(&at_limit))["verified"], true);

    data.push(b' ');
    fs::write(&case.record, &data).unwrap();
    failure(
        &case.invoke("verify", "saved decision.json"),
        1,
        "oversized",
    );
    let projection = case.invoke("explain", "saved decision.json");
    assert_eq!(one(success(&projection))["projection"], "WITHHELD");
}

#[test]
fn wesley_provenance_matches_the_declaration_and_parser() {
    use sha2::{Digest, Sha256};

    fn digest(file: &str) -> String {
        let bytes = fs::read(file).unwrap_or_else(|err| panic!("Cannot read {file} ({err})"));
        format!("{:x}", Sha256::digest(bytes))
    }

    let source = digest("cli/remit.graphql");
    let manifest: Value =
        serde_json::from_slice(&fs::read("cli/generated/cli.provenance.json").unwrap()).unwrap();
    assert_eq!(manifest["sourceDigest"], source);
    let outputs = manifest["outputs"].as_array().unwrap();
    let [parser] = outputs.as_slice() else {
        panic!("Expected one standalone parser");
    };
    assert_eq!(parser["path"], "cli.rs");
    assert_eq!(parser["sha256"], digest("cli/generated/cli.rs"));
}

#[test]
fn paths_can_follow_options_and_contain_equals() {
    let case = Case::setup();
    let dir = case.dir.path();
    fs::copy(dir.join("request.json"), dir.join("a=b")).unwrap();
    let result = Command::new(CLI)
        .current_dir(dir)
        .args([
            "evaluate",
            "--trust",
            "trust.json",
            "--evidence",
            "evidence",
            "a=b",
        ])
        .output()
        .unwrap();
    assert_eq!(
        success(&result),
        success(&case.invoke("evaluate", "request.json"))
    );
}

#[cfg(target_os = "linux")]
#[test]
fn native_paths_survive_argument_parsing() {
    use std::{ffi::OsStr, os::unix::ffi::OsStrExt};
    let case = Case::setup();
    let dir = case.dir.path();
    let request = OsStr::from_bytes(b"request-\xff");
    let snapshot = OsStr::from_bytes(b"evidence-\xfe");
    let pins = OsStr::from_bytes(b"trust-\xfd");
    let expected = case.invoke("evaluate", "request.json");
    for (src, dest) in [
        ("request.json", request),
        ("evidence", snapshot),
        ("trust.json", pins),
    ] {
        fs::rename(dir.join(src), dir.join(dest)).unwrap();
    }
    let result = Command::new(CLI)
        .current_dir(dir)
        .arg("evaluate")
        .arg(request)
        .arg("--trust")
        .arg(pins)
        .arg("--evidence")
        .arg(snapshot)
        .output()
        .unwrap();
    assert_eq!(success(&result), success(&expected));
}

#[test]
fn reject_partial_pins_and_unsupported_syntax() {
    for args in [
        &["explain", "r", "--trust", "PRIVATE"][..],
        &["explain", "r", "--evidence", "PRIVATE"],
        &["explain", "r", "--trust=PRIVATE", "--evidence", "e"],
        &["explain", "r", "--trust", "t", "--evidence", "-"],
        &["explain", "r", "--trust", "", "--evidence", "e"],
        &["explain", "--", "r"],
        &["explain", "-"],
        &["explain", ""],
        &["explain", "r", "--help"],
        &["explain", "--schema"],
        &["--version"],
        &["--dry-run", "explain", "r"],
    ] {
        failure(&run(args), 2, "usage");
    }
}
