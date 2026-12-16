//! This module owns JSON Lines, opt-in prose and published schemas.
use crate::{Failure, cli};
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

pub(crate) fn schemas(only: Option<&str>) -> Result<Vec<u8>, Failure> {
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
        if only.is_some_and(|success| id != success && id != "remit.error") {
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

pub(crate) fn help(command: Option<&str>, human: bool) -> Result<Vec<u8>, Failure> {
    let name = command.unwrap_or(cli::TOOL);
    let description = match command {
        Some(id) => cli::lookup(id).ok_or(Failure::Encoding)?.intent,
        None => {
            "Check an offline authority decision. No command grants authority or executes an action."
        }
    };
    // Document the paired options and the specific output contracts for each operation.
    let (usage, success) = match command {
        Some("evaluate") => (
            "remit evaluate REQUEST --evidence DIR --trust FILE",
            Some("remit.decision"),
        ),
        Some("verify") => (
            "remit verify RECEIPT --evidence DIR --trust FILE",
            Some("remit.verification"),
        ),
        Some("explain") => (
            "remit explain RECEIPT [--evidence DIR --trust FILE]",
            Some("remit.explanation"),
        ),
        None => ("remit <evaluate|verify|explain> --help", None),
        _ => return Err(Failure::Encoding),
    };
    let options = "DIR contains snapshot.json. FILE is independent operator configuration. Use --human or --humanize for prose, --help for usage, and remit --schema for JSON Schemas.";
    if human {
        return Ok(format!("{usage}\n\n{description}\n\n{options}").into_bytes());
    }
    let mut result = encode(
        &json!({"_schema":meta("help"),"event":"help","command":name,
        "usage":usage,"description":description,"options":options}),
    )?;
    result.push(b'\n');
    result.extend(schemas(success)?);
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
