//! This module owns JSON Lines, opt-in prose and published schemas.
use crate::{Failure, arguments::Action};
use remit::{Decision, Error, Judgment};
use serde_json::{Value, json};

const SCHEMAS: [&str; 6] = [
    include_str!("../../schemas/decision.json"),
    include_str!("../../schemas/verification.json"),
    include_str!("../../schemas/explanation.json"),
    include_str!("../../schemas/help.json"),
    include_str!("../../schemas/error.json"),
    include_str!("../../schemas/schema.json"),
];

fn encode(value: &Value) -> Result<Vec<u8>, Failure> {
    serde_json::to_vec(value).map_err(|_| Failure::Encoding)
}

fn meta(name: &str) -> Value {
    json!({"id":format!("remit.{name}"),"version":"1.0.0"})
}

fn judgment(decision: &Decision) -> &'static str {
    match decision.receipt().judgment() {
        Judgment::Authorized => "Authorized",
        Judgment::Denied => "Denied",
        Judgment::Underdetermined => "Underdetermined",
        Judgment::Inconsistent => "Inconsistent",
    }
}

pub(crate) fn decision(result: &Decision, human: bool) -> Result<Vec<u8>, Failure> {
    if human {
        return Ok(
            format!("{} at the supplied cut. No grant issued.", judgment(result)).into_bytes(),
        );
    }
    result.to_json().map_err(Failure::Input)
}

pub(crate) fn verification(result: &Decision, human: bool) -> Result<Vec<u8>, Failure> {
    use std::fmt::Write;
    let mut id = String::with_capacity(64);
    for byte in result.receipt().identity() {
        write!(id, "{byte:02x}").map_err(|_| Failure::Encoding)?;
    }
    let answer = judgment(result);
    if human {
        return Ok(format!(
            "Verified receipt {id}\n{answer} at the supplied cut. No grant issued."
        )
        .into_bytes());
    }
    encode(
        &json!({"_schema":meta("verification"),"event":"verification","verified":true,
        "judgment":answer,"id":id}),
    )
}

pub(crate) fn explanation(answer: &str, human: bool) -> Result<Vec<u8>, Failure> {
    if human {
        return Ok(answer.as_bytes().to_vec());
    }
    encode(&json!({"_schema":meta("explanation"),"event":"explanation","projection":answer}))
}

fn success(action: Action) -> &'static str {
    match action {
        Action::Evaluate => "remit.decision",
        Action::Verify => "remit.verification",
        Action::Explain => "remit.explanation",
    }
}

pub(crate) fn schemas(only: Option<Action>) -> Result<Vec<u8>, Failure> {
    let mut lines = Vec::new();
    for source in SCHEMAS {
        let schema: Value = serde_json::from_str(source).map_err(|_| Failure::Encoding)?;
        let fields = schema
            .pointer("/properties/_schema/properties")
            .ok_or(Failure::Encoding)?;
        let id = fields
            .pointer("/id/const")
            .and_then(Value::as_str)
            .ok_or(Failure::Encoding)?;
        if only.is_some_and(|a| id != success(a) && id != "remit.error") {
            continue;
        }
        if !lines.is_empty() {
            lines.push(b'\n');
        }
        lines.extend(encode(&json!({"_schema":meta("schema"),"event":"schema",
            "id":id,"version":fields.pointer("/version/const").ok_or(Failure::Encoding)?,"schema":schema}))?);
    }
    Ok(lines)
}

fn topic(action: Option<Action>) -> (&'static str, &'static str) {
    match action {
        Some(Action::Evaluate) => (
            "remit evaluate REQUEST --evidence DIR --trust FILE",
            "Evaluate at a pinned cut. Save the private JSON line for replay. Success means the decision was computed.",
        ),
        Some(Action::Verify) => (
            "remit verify RECEIPT --evidence DIR --trust FILE",
            "Replay the original request. Success means the receipt matches, even for a denial.",
        ),
        Some(Action::Explain) => (
            "remit explain RECEIPT [--evidence DIR --trust FILE]",
            "Return only the approved projection. Missing or unverifiable evidence returns WITHHELD.",
        ),
        None => (
            "remit <evaluate|verify|explain> --help",
            "Check an offline authority decision. No command grants authority or executes an action.",
        ),
    }
}

pub(crate) fn help(action: Option<Action>, human: bool) -> Result<Vec<u8>, Failure> {
    let name = action.map_or("remit", Action::name);
    let (usage, description) = topic(action);
    let options = "DIR contains snapshot.json. FILE is independent operator configuration. Use --human or --humanize for prose, --help for usage, and remit --schema for JSON Schemas.";
    if human {
        return Ok(format!("{usage}\n\n{description}\n\n{options}").into_bytes());
    }
    let mut result = encode(
        &json!({"_schema":meta("help"),"event":"help","command":name,
        "usage":usage,"description":description,"options":options}),
    )?;
    result.push(b'\n');
    result.extend(schemas(action)?);
    Ok(result)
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

pub(crate) fn failure(err: &Failure, human: bool) -> Vec<u8> {
    let (code, message) = match err {
        Failure::Usage => ("usage", "Invalid arguments. Run remit --help.".to_owned()),
        Failure::Read(e) => (
            "read",
            format!(
                "Cannot read a required local file ({}). Check the paths and permissions.",
                e.kind()
            ),
        ),
        Failure::Write => ("write", "Could not write the complete response.".to_owned()),
        Failure::Input(e) => (label(*e), e.to_string()),
        Failure::Encoding => (
            "encoding",
            "Could not encode a complete response.".to_owned(),
        ),
    };
    if human {
        return message.into_bytes();
    }
    json!({"_schema":meta("error"),"event":"error","code":code,"message":message})
        .to_string()
        .into_bytes()
}
