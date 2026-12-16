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

fn isolated(dir: &Path) -> Command {
    let mut cmd = Command::new(CLI);
    cmd.current_dir(dir)
        .env_clear()
        .env("HOME", dir)
        .env("XDG_STATE_HOME", dir.join("state"));
    cmd
}

fn run(args: &[&str]) -> Output {
    let dir = tempfile::tempdir().unwrap();
    let root = Path::new("examples/offline").canonicalize().unwrap();
    let mut cmd = isolated(dir.path());
    for arg in args {
        if let Some(file) = arg.strip_prefix("examples/offline/") {
            cmd.arg(root.join(file));
        } else {
            cmd.arg(arg);
        }
    }
    cmd.output().unwrap()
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

fn schemas() -> &'static [Value] {
    static DOCS: std::sync::OnceLock<Vec<Value>> = std::sync::OnceLock::new();
    DOCS.get_or_init(|| {
        let result = run(&["--schema"]);
        let rows: Vec<Value> = std::str::from_utf8(success(&result))
            .unwrap()
            .lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect();
        let docs: Vec<_> = rows
            .iter()
            .filter(|v| v["event"] == "schema")
            .cloned()
            .collect();
        for row in &rows {
            validate(row, &docs);
        }
        docs
    })
}

fn validate(value: &Value, docs: &[Value]) {
    let meta = &value["_schema"];
    let doc = docs
        .iter()
        .find(|s| s["id"] == meta["id"] && s["version"] == meta["version"])
        .expect("published schema");
    jsonschema::validator_for(&doc["schema"])
        .unwrap()
        .validate(value)
        .unwrap();
}

fn events(bytes: &[u8]) -> Vec<Value> {
    let text = std::str::from_utf8(bytes).unwrap();
    assert!(text.ends_with('\n'));
    text.lines()
        .map(|line| {
            let row = serde_json::from_str(line).unwrap();
            validate(&row, schemas());
            row
        })
        .collect()
}

// Only compare the application payload. Native runs have distinct IDs and timestamps.
fn one(bytes: &[u8]) -> Value {
    let mut rows = events(bytes);
    assert_eq!(rows.len(), 3, "{rows:?}");
    assert_eq!(rows[0]["event"], "run");
    assert_eq!(rows[1]["event"], "result");
    assert_eq!(rows[2]["event"], "end");
    assert_eq!(rows[0]["run"], rows[1]["run"]);
    assert_eq!(rows[2]["run"], rows[1]["run"]);
    let mut result = rows.remove(1);
    for key in ["t", "run", "seq"] {
        result.as_object_mut().unwrap().remove(key).unwrap();
    }
    result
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
        isolated(self.dir.path())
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
        let decision = isolated(self.dir.path())
            .args([
                "evaluate",
                "request.json",
                "--evidence",
                "evidence",
                "--trust",
                "trust.json",
                "--out",
                "saved decision.json",
            ])
            .output()
            .unwrap();
        assert_eq!(one(success(&decision))["saved"], true);
    }
    fn update(&self, field: &str, substitute: &str) {
        let mut record: Value = serde_json::from_slice(&fs::read(&self.record).unwrap()).unwrap();
        record[field] = Value::from(substitute);
        fs::write(&self.record, record.to_string()).unwrap();
    }
}

#[test]
fn schemas_describe_themselves() {
    for (id, version, source) in [
        (
            "remit.evaluation",
            "1.0.0",
            include_str!("../../schemas/evaluation.json"),
        ),
        (
            "remit.verification",
            "2.0.0",
            include_str!("../../schemas/verification.json"),
        ),
        (
            "remit.explanation",
            "2.0.0",
            include_str!("../../schemas/explanation.json"),
        ),
    ] {
        let doc = schemas().iter().find(|row| row["id"] == id).unwrap();
        assert_eq!(doc["version"], version, "{id}");
        assert_eq!(
            doc["schema"]["$id"],
            format!("https://flyingrobots.dev/remit/schemas/{id}/{version}")
        );
        assert_eq!(
            doc["schema"],
            serde_json::from_str::<Value>(source).unwrap()
        );
        let validator = jsonschema::validator_for(&doc["schema"]).unwrap();
        assert!(!validator.is_valid(&serde_json::json!({})));
    }
}

#[test]
fn help_lists_success_and_error_schemas() {
    for (name, id) in [
        ("evaluate", "remit.evaluation"),
        ("verify", "remit.verification"),
        ("explain", "remit.explanation"),
    ] {
        let out = run(&[name, "--help"]);
        let rows = events(success(&out));
        assert!(
            rows.iter()
                .any(|d| d["event"] == "command" && d["name"] == name)
        );
        for expected in [id, "parley-vous.error", "parley-vous.startup.failed"] {
            assert!(rows.iter().any(|d| d["id"] == expected), "{expected}");
        }
    }
}

#[test]
fn help_never_runs_the_command() {
    let case = Case::setup();
    let out = isolated(case.dir.path())
        .args(["evaluate", "--help"])
        .output()
        .unwrap();
    assert!(!events(success(&out)).iter().any(|d| d["event"] == "result"));
    assert!(!case.record.exists());
}

#[test]
fn trusted_operator_can_save_verified_bytes() {
    let case = Case::setup();
    case.save();
    let original: Value = serde_json::from_slice(&fs::read(&case.record).unwrap()).unwrap();
    let schema: Value = serde_json::from_str(include_str!("../../schemas/decision.json")).unwrap();
    jsonschema::validator_for(&schema)
        .unwrap()
        .validate(&original)
        .unwrap();
    assert_eq!(original["judgment"], "Authorized");
    assert_eq!(
        original["id"],
        include_str!("../../tests/root.hex").lines().nth(1).unwrap()
    );
    let check = case.invoke("verify", "saved decision.json");
    let verified = one(success(&check));
    assert_eq!(verified["_schema"]["id"], "remit.verification");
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
    assert_eq!(one(success(&first)), one(success(&other)));
    assert_eq!(one(&first.stdout)["projection"], "WITHHELD");
}

#[test]
fn claimed_judgment_is_never_disclosed() {
    let case = Case::setup();
    case.save();
    case.update("judgment", "Denied");
    let out = case.invoke("explain", "saved decision.json");
    let absent = case.invoke("explain", "no-such-file");
    assert_eq!(one(success(&out)), one(success(&absent)));
    assert_eq!(one(&out.stdout)["projection"], "WITHHELD");
}

fn failure(output: &Output, status: i32, code: &str) {
    assert_eq!(output.status.code(), Some(status));
    let err = events(&output.stderr);
    assert_eq!(err.len(), 1);
    if status == 3 {
        assert_eq!(output.stdout, b"");
        assert_eq!(err[0]["_schema"]["id"], "parley-vous.startup.failed");
        assert_eq!(err[0]["event"], "startup.failed");
    } else {
        let rows = events(&output.stdout);
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0]["event"], "run");
        assert_eq!(rows[1]["event"], "end");
        assert_eq!(err[0]["event"], "error");
        assert_eq!(err[0]["code"], format!("remit.{code}"));
        assert_eq!(err[0]["run"], rows[0]["run"]);
    }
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
    failure(&out, 3, "usage");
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
    failure(&out, 3, "usage");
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
    let rows = events(success(&run(&["--help"])));
    for doc in schemas()
        .iter()
        .filter(|doc| doc["id"].as_str().unwrap().starts_with("remit."))
    {
        assert!(
            rows.iter()
                .any(|row| row["id"] == doc["id"] && row["schema"] == doc["schema"])
        );
    }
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
    assert_eq!(one(success(&answer)), one(success(&absent)));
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
        failure(&out,3,"usage");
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
    assert_eq!(manifest["modes"]["parleyVous"], true);
    let outputs = manifest["outputs"].as_array().unwrap();
    let [parser] = outputs.as_slice() else {
        panic!("Expected one native parser");
    };
    assert_eq!(parser["path"], "cli.rs");
    assert_eq!(parser["sha256"], digest("cli/generated/cli.rs"));
}

#[test]
fn paths_can_follow_options_and_contain_equals() {
    let case = Case::setup();
    let dir = case.dir.path();
    fs::copy(dir.join("request.json"), dir.join("a=b")).unwrap();
    let result = isolated(dir)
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
        one(success(&result)),
        one(success(&case.invoke("evaluate", "request.json")))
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
    let result = isolated(dir)
        .arg("evaluate")
        .arg(request)
        .arg("--trust")
        .arg(pins)
        .arg("--evidence")
        .arg(snapshot)
        .output()
        .unwrap();
    assert_eq!(one(success(&result)), one(success(&expected)));
}

#[test]
fn reject_partial_pins_and_unsupported_syntax() {
    for args in [
        &["explain", "r", "--trust", "PRIVATE"][..],
        &["explain", "r", "--evidence", "PRIVATE"],
    ] {
        failure(&run(args), 2, "usage");
    }
    failure(&run(&["explain", "r", "--help"]), 3, "usage");
    for args in [
        &["explain", "--", "r"][..],
        &["--dry-run", "explain", "r"],
        &["explain", "r", "--trust=PRIVATE", "--evidence", "e"],
        &["explain", "r", "--trust", "t", "--evidence", "-"],
        &["explain", "r", "--trust", "", "--evidence", "e"],
        &["explain", "-"],
        &["explain", ""],
    ] {
        assert_eq!(one(success(&run(args)))["projection"], "WITHHELD");
    }
    let discovery = run(&["explain", "--schema"]);
    assert!(
        events(success(&discovery))
            .iter()
            .any(|d| d["id"] == "remit.explanation")
    );
}

#[test]
fn attached_output_cannot_alias_an_encoded_operand() {
    let case = Case::setup();
    let dir = case.dir.path();
    // A literal input starts with the native encoding marker. The output is
    // spelled like the internal encoding of that input.
    fs::rename(dir.join("request.json"), dir.join("remit:os:a")).unwrap();
    let output = "remit:os:72656d69743a6f733a61";
    let result = isolated(dir)
        .args([
            "evaluate",
            "remit:os:a",
            "--trust",
            "trust.json",
            "--evidence",
            "evidence",
            &format!("--out={output}"),
        ])
        .output()
        .unwrap();
    assert_eq!(one(success(&result))["saved"], true);
    assert!(dir.join(output).is_file());
}

#[test]
#[cfg(target_os = "linux")]
fn dashed_marker_is_a_distinct_path() {
    use std::{ffi::OsStr, os::unix::ffi::OsStrExt};
    let case = Case::setup();
    let dir = case.dir.path();
    let pins = dir.join(OsStr::from_bytes(b"-\xff"));
    let original = fs::read(dir.join("trust.json")).unwrap();
    fs::write(&pins, &original).unwrap();
    let result = isolated(dir)
        .args(["evaluate", "request.json", "--evidence", "evidence"])
        .arg(OsStr::from_bytes(b"--trust=-\xff"))
        .arg("--out=-remit:os:2dff")
        .output()
        .unwrap();
    assert_eq!(one(success(&result))["saved"], true);
    assert!(dir.join("-remit:os:2dff").is_file());
    assert_eq!(fs::read(pins).unwrap(), original);
}

#[test]
fn version_control_uses_the_generated_message() {
    let out = run(&["--version"]);
    let result: Value = serde_json::from_slice(success(&out)).unwrap();
    let doc: Value = serde_json::from_str(include_str!("../../schemas/version.json")).unwrap();
    jsonschema::validator_for(&doc)
        .unwrap()
        .validate(&result)
        .unwrap();
    assert_eq!(result["version"], env!("CARGO_PKG_VERSION"));
}
