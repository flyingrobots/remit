//! Public contract with the independent Root vector as the byte oracle.
#![forbid(unsafe_code)]
use proptest::prelude::*;
use remit::{Error, Judgment, Pinned};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

const TRUST: &[u8] = include_bytes!("../examples/offline/trust.json");
const REQUEST: &[u8] = include_bytes!("../examples/offline/request.json");
const SNAPSHOT: &[u8] = include_bytes!("../examples/offline/evidence/snapshot.json");
const GOLDEN: &str = include_str!("../../tests/root.hex");

fn snapshot() -> Value {
    serde_json::from_slice(SNAPSHOT).unwrap()
}

fn pin(request: &[u8], evidence: &[u8], projection: &str) -> Pinned {
    let trust = json!({
        "format": "remit.trust.v1",
        "request_sha256": format!("{:x}",Sha256::digest(request)),
        "snapshot_sha256": format!("{:x}",Sha256::digest(evidence)),
        "projection": projection,
    });
    Pinned::load(trust.to_string().as_bytes()).expect("independent pins")
}

fn outcome(evidence: &Value) -> Judgment {
    let bytes = serde_json::to_vec(evidence).unwrap();
    pin(REQUEST, &bytes, "Restricted")
        .evaluate(REQUEST, &bytes)
        .unwrap()
        .receipt()
        .judgment()
}

fn receipt() -> Vec<u8> {
    Pinned::load(TRUST)
        .unwrap()
        .evaluate(REQUEST, SNAPSHOT)
        .unwrap()
        .to_json()
        .unwrap()
}

#[test]
fn independent_root_bytes() {
    let record: Value = serde_json::from_slice(&receipt()).unwrap();
    assert_eq!(record["id"], GOLDEN.lines().nth(1).unwrap());
    assert_eq!(record["canonical"], GOLDEN.lines().nth(2).unwrap());
    assert_eq!(record["judgment"], "Authorized");
}

#[test]
fn replay_from_separate_observer() {
    let original = receipt();
    let verified = Pinned::load(TRUST)
        .unwrap()
        .verify(&original, SNAPSHOT)
        .unwrap();
    assert_eq!(verified.receipt().judgment(), Judgment::Authorized);
    assert_eq!(verified.to_json().unwrap(), original);
}

fn withdrawn(closed: bool) -> Value {
    let mut data = snapshot();
    data["closed"] = json!(closed);
    data["facts"]
        .as_array_mut()
        .unwrap()
        .push(json!({"Withdraw":{
        "id": 2, "by": 1, "subject": {"Link":1}, "resources":1,
        "issued":{"authority":1,"application":1},
        "effective":{"authority":1,"application":1},
        "lost":null, "jurisdiction":"Yes","standing":"Yes"}}));
    data
}

#[test]
fn covered_withdrawal_denies() {
    assert_eq!(outcome(&withdrawn(true)), Judgment::Denied);
}

#[test]
fn withdrawal_without_inventory_stays_open() {
    assert_eq!(outcome(&withdrawn(false)), Judgment::Underdetermined);
}

#[test]
fn closed_routes_with_unknown_standing() {
    let mut data = snapshot();
    data["facts"][0]["Right"]["standing"] = json!("Open");
    assert_eq!(outcome(&data), Judgment::Underdetermined);
}

#[test]
fn decisive_conflict() {
    let mut data = snapshot();
    data["facts"][0]["Right"]["standing"] = json!("Conflict");
    assert_eq!(outcome(&data), Judgment::Inconsistent);
}

#[test]
fn exhaustion_remains_a_judgment() {
    let mut data = snapshot();
    data["fuel"] = json!(0);
    assert_eq!(outcome(&data), Judgment::Underdetermined);
}

#[test]
fn wrong_request_even_if_json_equivalent() {
    let other = [REQUEST, b" "].concat();
    assert_eq!(
        Pinned::load(TRUST)
            .unwrap()
            .evaluate(&other, SNAPSHOT)
            .err(),
        Some(Error::InputMismatch)
    );
}

#[test]
fn historical_receipt_needs_original_evidence() {
    let later = serde_json::to_vec(&withdrawn(true)).unwrap();
    assert_eq!(
        pin(REQUEST, &later, "Verdict")
            .verify(&receipt(), &later)
            .err(),
        Some(Error::ReceiptMismatch)
    );
}

#[test]
fn ambiguous_request_rejected_even_when_pinned() {
    let bytes = std::str::from_utf8(REQUEST)
        .unwrap()
        .replace("\"actor\": 1", "\"actor\": 3, \"actor\": 1");
    let request = bytes.as_bytes();
    assert_eq!(
        pin(request, SNAPSHOT, "Verdict")
            .evaluate(request, SNAPSHOT)
            .err(),
        Some(Error::InvalidRequest)
    );
}

#[test]
fn unsupported_version() {
    let mut data = snapshot();
    data["format"] = json!("remit.snapshot.v2");
    let bytes = data.to_string();
    let evidence = bytes.as_bytes();
    assert_eq!(
        pin(REQUEST, evidence, "Verdict")
            .evaluate(REQUEST, evidence)
            .err(),
        Some(Error::InvalidSnapshot)
    );
}

#[test]
fn trust_cannot_come_from_request() {
    let mut data: Value = serde_json::from_slice(REQUEST).unwrap();
    data["projection"] = json!("Verdict");
    let bytes = data.to_string();
    let request = bytes.as_bytes();
    assert_eq!(
        pin(request, SNAPSHOT, "Verdict")
            .evaluate(request, SNAPSHOT)
            .err(),
        Some(Error::InvalidRequest)
    );
}

#[test]
fn trust_requires_an_explicit_policy() {
    let mut trust: Value = serde_json::from_slice(TRUST).unwrap();
    trust.as_object_mut().unwrap().remove("projection");
    assert_eq!(
        Pinned::load(trust.to_string().as_bytes()).err(),
        Some(Error::InvalidTrust)
    );
}

#[test]
fn bounded_delivery() {
    let evidence = vec![b' '; 65537];
    assert_eq!(
        pin(REQUEST, &evidence, "Verdict")
            .evaluate(REQUEST, &evidence)
            .err(),
        Some(Error::Oversized)
    );
}

#[test]
fn forged_judgment_fails_before_projection() {
    let mut data: Value = serde_json::from_slice(&receipt()).unwrap();
    data["judgment"] = json!("Denied");
    let record = data.to_string();
    let host = Pinned::load(TRUST).unwrap();
    assert_eq!(
        host.verify(record.as_bytes(), SNAPSHOT).err(),
        Some(Error::ReceiptMismatch)
    );
    assert_eq!(host.explain(record.as_bytes(), SNAPSHOT), "WITHHELD");
}

#[test]
fn decision_judgment_requires_a_string() {
    let mut data: Value = serde_json::from_slice(&receipt()).unwrap();
    data["judgment"] = json!({"Authorized": null});
    let record = data.to_string();
    let host = Pinned::load(TRUST).unwrap();
    assert_eq!(
        host.verify(record.as_bytes(), SNAPSHOT).err(),
        Some(Error::InvalidReceipt)
    );
    assert_eq!(host.explain(record.as_bytes(), SNAPSHOT), "WITHHELD");
}

#[test]
fn occurrence_projection() {
    assert_eq!(
        pin(REQUEST, SNAPSHOT, "Occurrence").explain(&receipt(), SNAPSHOT),
        "Reported"
    );
}

#[test]
fn verdict_projection() {
    assert_eq!(
        pin(REQUEST, SNAPSHOT, "Verdict").explain(&receipt(), SNAPSHOT),
        "Authorized"
    );
}

#[test]
fn restricted_hides_existence() {
    let p = pin(REQUEST, SNAPSHOT, "Restricted");
    assert_eq!(p.explain(&receipt(), SNAPSHOT), "WITHHELD");
    assert_eq!(p.explain(b"missing", b""), "WITHHELD");
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 48, failure_persistence: None,
        rng_seed: proptest::test_runner::RngSeed::Fixed(29), ..ProptestConfig::default() })]
    #[test]
    fn changed_evidence_never_replays(i in 0..SNAPSHOT.len(), mask in 1_u8..=255) {
        let mut altered = SNAPSHOT.to_vec();
        altered[i] ^= mask;
        let host = Pinned::load(TRUST).unwrap();
        prop_assert_eq!(host.verify(&receipt(),&altered).err(), Some(Error::InputMismatch));
    }

    #[test]
    fn arbitrary_record_requires_reconstruction(bytes in proptest::collection::vec(any::<u8>(),0..512)) {
        let host = Pinned::load(TRUST).unwrap();
        prop_assert!(host.verify(&bytes,SNAPSHOT).is_err());
        prop_assert_eq!(host.explain(&bytes,SNAPSHOT),"WITHHELD");
    }

    #[test]
    fn replay_with_variable_fuel(fuel in 0_u64..=4096) {
        let mut data = snapshot();
        data["fuel"] = json!(fuel);
        let bytes = serde_json::to_vec(&data).unwrap();
        let host = pin(REQUEST,&bytes,"Verdict");
        let original = host.evaluate(REQUEST,&bytes).unwrap();
        let verified = host.verify(&original.to_json().unwrap(),&bytes).unwrap();
        prop_assert_eq!(verified.receipt().canonical(),original.receipt().canonical());
    }
}

#[test]
fn repinned_fuel_cannot_relabel_an_existing_delivery() {
    let mut data = snapshot();
    data["fuel"] = json!(4097);
    let bytes = serde_json::to_vec(&data).unwrap();
    let other = pin(REQUEST, &bytes, "Verdict");
    // Both requests are capped at 4096. The canonical decision stays identical.
    let replay = other.evaluate(REQUEST, &bytes).unwrap();
    let first = Pinned::load(TRUST)
        .unwrap()
        .evaluate(REQUEST, SNAPSHOT)
        .unwrap();
    assert_eq!(first.receipt().canonical(), replay.receipt().canonical());
    assert_eq!(
        other.verify(&first.to_json().unwrap(), &bytes).err(),
        Some(Error::ReceiptMismatch)
    );
}

#[test]
fn projection_requires_a_literal_name() {
    let mut trust: Value = serde_json::from_slice(TRUST).unwrap();
    trust["projection"] = json!({"Verdict":null});
    assert_eq!(
        Pinned::load(&serde_json::to_vec(&trust).unwrap()).err(),
        Some(Error::InvalidTrust)
    );
}

#[test]
fn permission_requires_a_name() {
    let mut data: Value = serde_json::from_slice(REQUEST).unwrap();
    data["request"]["permission"] = json!({"Submit":null});
    let bytes = serde_json::to_vec(&data).unwrap();
    assert_eq!(
        pin(&bytes, SNAPSHOT, "Verdict")
            .evaluate(&bytes, SNAPSHOT)
            .err(),
        Some(Error::InvalidRequest)
    );
}

#[test]
fn evidence_requires_a_truth_name() {
    let mut data = snapshot();
    data["fresh"] = json!({"Yes":null});
    let bytes = serde_json::to_vec(&data).unwrap();
    assert_eq!(
        pin(REQUEST, &bytes, "Verdict")
            .evaluate(REQUEST, &bytes)
            .err(),
        Some(Error::InvalidSnapshot)
    );
}

#[test]
fn checkpoint_requires_a_boundary_name() {
    let mut data = snapshot();
    data["boundary"] = json!({"Admission":null});
    let bytes = serde_json::to_vec(&data).unwrap();
    assert_eq!(
        pin(REQUEST, &bytes, "Verdict")
            .evaluate(REQUEST, &bytes)
            .err(),
        Some(Error::InvalidSnapshot)
    );
}
