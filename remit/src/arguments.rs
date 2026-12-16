//! Adapt native file names and Remit's disclosure rules to the Wesley grammar.
use crate::{
    Failure,
    cli::{self, CliAction, CliArgs},
};
use std::{ffi::OsString, path::PathBuf};

pub(crate) struct Inputs {
    pub path: PathBuf,
    pub evidence: PathBuf,
    pub trust: PathBuf,
}

pub(crate) enum Command {
    Help(Option<&'static str>),
    Schemas,
    Withheld,
    Evaluate(Inputs),
    Verify(Inputs),
    Explain(Inputs),
}

// Wesley parses strings. Pass the index of every path, even a UTF-8 path,
// so no file name can collide with a placeholder or suffer a lossy conversion.
// Remit v0.1 accepts separate, nonempty operands without a leading dash.
fn token(index: usize, arg: &OsString) -> Result<String, Failure> {
    if arg.is_empty() || arg == "-" || arg == "--" {
        return Err(Failure::Usage);
    }
    if index == 0 || arg.as_encoded_bytes().starts_with(b"-") {
        let name = arg.to_str().ok_or(Failure::Usage)?;
        if name.contains('=') {
            return Err(Failure::Usage);
        }
        return Ok(name.to_owned());
    }
    Ok(index.to_string())
}

pub(crate) fn parse(raw: &[OsString]) -> Result<Command, Failure> {
    if matches!(raw, [arg] if arg == "--schema") {
        return Ok(Command::Schemas);
    }
    let tokens = raw
        .iter()
        .enumerate()
        .map(|(i, arg)| token(i, arg))
        .collect::<Result<Vec<_>, _>>()?;
    let path = |index: &str| {
        let i = index.parse::<usize>().map_err(|_| Failure::Usage)?;
        raw.get(i).map(PathBuf::from).ok_or(Failure::Usage)
    };
    let inputs = |file: &str, evidence: &str, trust: &str| -> Result<Inputs, Failure> {
        Ok(Inputs {
            path: path(file)?,
            evidence: path(evidence)?,
            trust: path(trust)?,
        })
    };
    match cli::parse(&tokens).map_err(|_| Failure::Usage)? {
        CliAction::Help { command, .. } => Ok(Command::Help(command)),
        CliAction::Version { .. } => Err(Failure::Usage),
        CliAction::Command(CliArgs::Evaluate(args)) => Ok(Command::Evaluate(inputs(
            &args.request,
            &args.evidence,
            &args.trust,
        )?)),
        CliAction::Command(CliArgs::Verify(args)) => Ok(Command::Verify(inputs(
            &args.receipt,
            &args.evidence,
            &args.trust,
        )?)),
        CliAction::Command(CliArgs::Explain(args)) => match (args.evidence, args.trust) {
            (Some(evidence), Some(trust)) => {
                Ok(Command::Explain(inputs(&args.receipt, &evidence, &trust)?))
            }
            (None, None) => Ok(Command::Withheld),
            _ => Err(Failure::Usage),
        },
    }
}
