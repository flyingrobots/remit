//! Bind Remit's generated result bodies to Parley-vous's wire contracts.
use crate::{Failure, cli};
use parley_vous::bridge::{DeclaredType, ToolDeclaration};
use remit::{
    Decision, Error, Judgment,
    messages::{Evaluation, Explanation, SchemaRef, Verification},
};
use serde_json::{Map, Value, json};
use std::fmt::Write;

pub(crate) type Record = Map<String, Value>;

fn declared(id: &str, version: &str, schema: &str) -> Option<DeclaredType> {
    Some(DeclaredType {
        id: id.into(),
        version: version.into(),
        schema: Some(serde_json::from_str(schema).ok()?),
    })
}

pub(crate) fn tool() -> Option<ToolDeclaration> {
    let evaluation = declared(
        Evaluation::SCHEMA_ID,
        Evaluation::SCHEMA_VERSION,
        include_str!("../../schemas/evaluation.json"),
    )?;
    let verification = declared(
        Verification::SCHEMA_ID,
        Verification::SCHEMA_VERSION,
        include_str!("../../schemas/verification.json"),
    )?;
    let explanation = declared(
        Explanation::SCHEMA_ID,
        Explanation::SCHEMA_VERSION,
        include_str!("../../schemas/explanation.json"),
    )?;
    cli::tool_declaration(
        None,
        |command| {
            let (record, reads, writes): (_, &[&str], &[&str]) = match command.id {
                "evaluate" => (
                    &evaluation,
                    &["request", "snapshot", "trust"],
                    &["private decision if --out is set"],
                ),
                "verify" => (&verification, &["decision", "snapshot", "trust"], &[]),
                "explain" => (
                    &explanation,
                    &["decision, snapshot and trust only when pinned"],
                    &[],
                ),
                _ => return cli::CommandPolicy::default(),
            };
            cli::CommandPolicy {
                reads,
                writes,
                records: cli::summary(record.clone()),
                ..Default::default()
            }
        },
        |_| None,
    )
}

fn schema(id: &str, version: &str) -> SchemaRef {
    SchemaRef {
        id: id.into(),
        version: version.into(),
    }
}

fn record(result: impl serde::Serialize) -> Result<Record, Failure> {
    match serde_json::to_value(result) {
        Ok(Value::Object(fields)) => Ok(fields),
        _ => Err(Failure::Encoding),
    }
}

fn id(decision: &Decision) -> Result<String, Failure> {
    let mut id = String::with_capacity(64);
    for byte in decision.receipt().identity() {
        write!(id, "{byte:02x}").map_err(|_| Failure::Encoding)?;
    }
    Ok(id)
}

fn judgment(decision: &Decision) -> Value {
    Value::from(match decision.receipt().judgment() {
        Judgment::Authorized => "Authorized",
        Judgment::Denied => "Denied",
        Judgment::Underdetermined => "Underdetermined",
        Judgment::Inconsistent => "Inconsistent",
    })
}

pub(crate) fn evaluation(decision: &Decision, saved: bool) -> Result<Record, Failure> {
    record(Evaluation {
        schema: schema(Evaluation::SCHEMA_ID, Evaluation::SCHEMA_VERSION),
        event: "result".into(),
        id: id(decision)?,
        judgment: serde_json::from_value(judgment(decision)).map_err(|_| Failure::Encoding)?,
        saved,
    })
}

pub(crate) fn verification(decision: &Decision) -> Result<Record, Failure> {
    record(Verification {
        schema: schema(Verification::SCHEMA_ID, Verification::SCHEMA_VERSION),
        event: "result".into(),
        id: id(decision)?,
        judgment: serde_json::from_value(judgment(decision)).map_err(|_| Failure::Encoding)?,
        verified: true,
    })
}

pub(crate) fn explanation(projection: &str) -> Result<Record, Failure> {
    record(Explanation {
        schema: schema(Explanation::SCHEMA_ID, Explanation::SCHEMA_VERSION),
        event: "result".into(),
        projection: serde_json::from_value(Value::from(projection))
            .map_err(|_| Failure::Encoding)?,
    })
}

fn label(error: Error) -> &'static str {
    match error {
        Error::InputMismatch => "input_mismatch",
        Error::InvalidRequest => "invalid_request",
        Error::InvalidSnapshot => "invalid_snapshot",
        Error::InvalidTrust => "invalid_trust",
        Error::Oversized => "oversized",
        Error::InvalidReceipt => "invalid_receipt",
        Error::ReceiptMismatch => "receipt_mismatch",
        _ => "evaluation",
    }
}

pub(crate) fn failure(err: &Failure) -> Record {
    let (code, problem) = match err {
        Failure::Usage => (
            "usage",
            "Supply both --evidence and --trust or omit both.".to_owned(),
        ),
        Failure::Read(e) => (
            "read",
            format!("Cannot read a required local file ({}).", e.kind()),
        ),
        Failure::Write => (
            "write",
            "Cannot save the complete private decision. Use a fresh file.".to_owned(),
        ),
        Failure::Input(e) => (label(*e), e.to_string()),
        Failure::Encoding => ("encoding", "Could not encode the response.".to_owned()),
    };
    let error = json!({"event":"error","code":format!("remit.{code}"),"problem":problem,"retryable":false,
        "_schema":{"id":parley_vous::messages::Error::SCHEMA_ID,"version":parley_vous::messages::Error::SCHEMA_VERSION}});
    error.as_object().cloned().unwrap_or_default()
}
