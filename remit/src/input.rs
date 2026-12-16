//! This module owns the v1 JSON vocabulary for direct, fresh requests.
use reference as r;
use serde::{Deserialize, Deserializer, de};
use std::fmt;

#[derive(Deserialize)]
#[serde(remote = "r::Truth")]
enum Truth {
    Yes,
    No,
    Open,
    Conflict,
}

#[derive(Deserialize)]
#[serde(remote = "r::Permission")]
enum Permission {
    Propose,
    Submit,
    Apply,
    Delegate,
}

#[derive(Deserialize)]
#[serde(remote = "r::Boundary")]
enum Boundary {
    Admission,
    Dispatch,
    Execution,
    Commit,
    Observation,
}

#[derive(Deserialize)]
#[serde(remote = "r::Cut", deny_unknown_fields)]
struct Cut {
    authority: u64,
    application: u64,
}

#[derive(Deserialize)]
#[serde(remote = "r::Scope", deny_unknown_fields)]
struct Scope {
    resources: u64,
    audience: u64,
    purpose: u64,
    package: u64,
    basis: u64,
    parent: Option<u64>,
    target: u64,
    budget: u64,
}

#[derive(Deserialize)]
#[serde(remote = "r::Policy", deny_unknown_fields)]
struct Policy {
    #[serde(deserialize_with = "digest")]
    law: r::Digest,
    epoch: u64,
    owner: u64,
    forbidden: u64,
    retain: bool,
    fuel: u64,
}

#[derive(Deserialize)]
#[serde(remote = "r::Payload", deny_unknown_fields)]
struct Payload {
    recipient: u64,
    rights: u64,
    depth: u64,
}

#[derive(Deserialize)]
struct Proposed(#[serde(with = "Payload")] r::Payload);
fn payload<'de, D: Deserializer<'de>>(d: D) -> Result<Option<r::Payload>, D::Error> {
    Ok(Option::<Proposed>::deserialize(d)?.map(|item| item.0))
}

#[derive(Deserialize)]
#[serde(remote = "r::Request", deny_unknown_fields)]
struct Request {
    actor: u64,
    represented: u64,
    #[serde(deserialize_with = "permission")]
    permission: r::Permission,
    #[serde(with = "Scope")]
    scope: r::Scope,
    #[serde(default, deserialize_with = "payload")]
    payload: Option<r::Payload>,
    #[serde(deserialize_with = "digest")]
    subject: r::Digest,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Question {
    pub format: String,
    #[serde(with = "Request")]
    pub request: r::Request,
}

#[derive(Deserialize)]
#[serde(remote = "r::Allocation", deny_unknown_fields)]
struct Right {
    id: u64,
    parent: Option<u64>,
    issuer: u64,
    holder: u64,
    exercise: u64,
    transfer: u64,
    depth: u64,
    #[serde(with = "Cut")]
    until: r::Cut,
    #[serde(with = "Scope")]
    scope: r::Scope,
    #[serde(deserialize_with = "truth")]
    standing: r::Truth,
}

#[derive(Deserialize)]
#[serde(remote = "r::Subject")]
enum Subject {
    Link(u64),
    Capability(#[serde(deserialize_with = "permission")] r::Permission),
    Principal(u64),
    Reinstate(u64),
}

#[derive(Deserialize)]
struct Position(#[serde(with = "Cut")] r::Cut);
fn lost<'de, D: Deserializer<'de>>(d: D) -> Result<Option<r::Cut>, D::Error> {
    Ok(Option::<Position>::deserialize(d)?.map(|item| item.0))
}

#[derive(Deserialize)]
#[serde(remote = "r::Withdrawal", deny_unknown_fields)]
struct Withdrawal {
    id: u64,
    by: u64,
    #[serde(with = "Subject")]
    subject: r::Subject,
    resources: u64,
    #[serde(with = "Cut")]
    issued: r::Cut,
    #[serde(with = "Cut")]
    effective: r::Cut,
    #[serde(default, deserialize_with = "lost")]
    lost: Option<r::Cut>,
    #[serde(deserialize_with = "truth")]
    jurisdiction: r::Truth,
    #[serde(deserialize_with = "truth")]
    standing: r::Truth,
}

#[derive(Deserialize)]
#[serde(remote = "r::Fact")]
enum Fact {
    Right(#[serde(with = "Right")] r::Allocation),
    Withdraw(#[serde(with = "Withdrawal")] r::Withdrawal),
}

#[derive(Deserialize)]
struct Entry(#[serde(with = "Fact")] r::Fact);

struct Facts;
impl<'de> de::Visitor<'de> for Facts {
    type Value = Vec<r::Fact>;
    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("up to 256 facts")
    }
    fn visit_seq<A: de::SeqAccess<'de>>(self, mut seq: A) -> Result<Self::Value, A::Error> {
        let mut records = Vec::new();
        while let Some(Entry(fact)) = seq.next_element()? {
            if records.len() >= 256 {
                return Err(de::Error::custom("too many facts"));
            }
            records.push(fact);
        }
        Ok(records)
    }
}

fn facts<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<r::Fact>, D::Error> {
    d.deserialize_seq(Facts)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Snapshot {
    pub format: String,
    #[serde(with = "Policy")]
    policy: r::Policy,
    #[serde(with = "Cut")]
    cut: r::Cut,
    #[serde(deserialize_with = "boundary")]
    boundary: r::Boundary,
    #[serde(deserialize_with = "digest")]
    profile: r::Digest,
    closed: bool,
    #[serde(deserialize_with = "truth")]
    clearance: r::Truth,
    #[serde(deserialize_with = "truth")]
    fresh: r::Truth,
    #[serde(deserialize_with = "truth")]
    submission: r::Truth,
    fuel: u64,
    output: u64,
    accounting: u64,
    #[serde(deserialize_with = "facts")]
    facts: Vec<r::Fact>,
}

impl Snapshot {
    pub(super) fn bind(self, request: r::Request) -> r::Materials {
        r::Materials {
            context: r::Context {
                request,
                policy: self.policy,
                cut: self.cut,
                mode: r::Mode::New,
                boundary: self.boundary,
                profile: self.profile,
                closed: self.closed,
                clearance: self.clearance,
                fresh: self.fresh,
                submission: self.submission,
                observation: None,
                admission: None,
                fuel: self.fuel,
                output: self.output,
                accounting: self.accounting,
            },
            facts: self.facts,
        }
    }
}

pub(super) fn digest<'de, D: Deserializer<'de>>(d: D) -> Result<r::Digest, D::Error> {
    let hex = String::deserialize(d)?;
    if hex.len() != 64
        || !hex
            .bytes()
            .all(|b| b.is_ascii_digit() || matches!(b, b'a'..=b'f'))
    {
        return Err(de::Error::custom("expected 64 lowercase hex digits"));
    }
    let mut bytes = [0; 32];
    for (byte, pair) in bytes.iter_mut().zip(hex.as_bytes().as_chunks::<2>().0) {
        *byte = u8::from_str_radix(str::from_utf8(pair).map_err(de::Error::custom)?, 16)
            .map_err(de::Error::custom)?;
    }
    Ok(bytes)
}

// Serde also accepts positional arrays for structs. The file profile requires
// named fields. Parse the typed value from the original bytes to catch duplicate
// keys even when the preliminary shape check would have collapsed them.
fn named(value: &serde_json::Value) -> bool {
    match value {
        serde_json::Value::Object(o) => o.values().all(named),
        serde_json::Value::Array(_) => false,
        _ => true,
    }
}

pub(super) fn object<T: de::DeserializeOwned>(bytes: &[u8]) -> Option<T> {
    shaped_object(bytes, |_| true)
}

pub(super) fn envelope(bytes: &[u8]) -> Option<crate::record::Envelope> {
    // The generated unit enum also accepts a map. The file requires a string.
    shaped_object(bytes, |v| v["judgment"].is_string())
}

fn shaped_object<T: de::DeserializeOwned>(
    bytes: &[u8],
    accepts: impl FnOnce(&serde_json::Value) -> bool,
) -> Option<T> {
    let value: serde_json::Value = serde_json::from_slice(bytes).ok()?;
    if !value.is_object() || !named(&value) || !accepts(&value) {
        return None;
    }
    serde_json::from_slice(bytes).ok()
}

pub(super) fn snapshot(bytes: &[u8]) -> Option<Snapshot> {
    let mut value: serde_json::Value = serde_json::from_slice(bytes).ok()?;
    let facts = value.as_object_mut()?.remove("facts")?;
    let entries = facts.as_array()?;
    if entries.len() > 256 || !entries.iter().all(named) || !named(&value) {
        return None;
    }
    serde_json::from_slice(bytes).ok()
}

// Serde also accepts a single-key map with a null value for a unit variant.
// Require a string before resolving any of the named values.
fn literal<'de, D: Deserializer<'de>>(
    d: D,
) -> Result<de::value::StringDeserializer<D::Error>, D::Error> {
    Ok(de::value::StringDeserializer::new(String::deserialize(d)?))
}

fn truth<'de, D: Deserializer<'de>>(d: D) -> Result<r::Truth, D::Error> {
    Truth::deserialize(literal(d)?)
}

fn permission<'de, D: Deserializer<'de>>(d: D) -> Result<r::Permission, D::Error> {
    Permission::deserialize(literal(d)?)
}

fn boundary<'de, D: Deserializer<'de>>(d: D) -> Result<r::Boundary, D::Error> {
    Boundary::deserialize(literal(d)?)
}
