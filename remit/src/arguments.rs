//! This module owns the local command grammar.
use crate::Failure;
use std::{ffi::OsString, path::PathBuf};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Action {
    Evaluate,
    Verify,
    Explain,
}
impl Action {
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Evaluate => "evaluate",
            Self::Verify => "verify",
            Self::Explain => "explain",
        }
    }

    fn parse(arg: &str) -> Result<Self, Failure> {
        match arg {
            "evaluate" => Ok(Self::Evaluate),
            "verify" => Ok(Self::Verify),
            "explain" => Ok(Self::Explain),
            _ => Err(Failure::Usage),
        }
    }
}

pub(crate) struct Inputs {
    pub path: PathBuf,
    pub evidence: PathBuf,
    pub trust: PathBuf,
}
pub(crate) enum Command {
    Help(Option<Action>),
    Schemas,
    Withheld,
    Run(Action, Inputs),
}

#[derive(Default)]
struct Options {
    evidence: Option<PathBuf>,
    trust: Option<PathBuf>,
    path: Option<PathBuf>,
}

fn take_path(args: &mut impl Iterator<Item = OsString>) -> Result<PathBuf, Failure> {
    let value = args.next().ok_or(Failure::Usage)?;
    if value.is_empty() || value.as_encoded_bytes().starts_with(b"-") {
        return Err(Failure::Usage);
    }
    Ok(PathBuf::from(value))
}

impl Options {
    fn parse(mut args: impl Iterator<Item = OsString>) -> Result<Self, Failure> {
        let mut options = Self::default();
        while let Some(part) = args.next() {
            match part.to_str() {
                Some("--trust") if options.trust.is_none() => {
                    options.trust = Some(take_path(&mut args)?);
                }
                Some("--evidence") if options.evidence.is_none() => {
                    options.evidence = Some(take_path(&mut args)?);
                }
                _ if options.path.is_none()
                    && !part.is_empty()
                    && !part.as_encoded_bytes().starts_with(b"-") =>
                {
                    options.path = Some(PathBuf::from(part));
                }
                _ => return Err(Failure::Usage),
            }
        }
        Ok(options)
    }

    fn finish(self, action: Action) -> Result<Command, Failure> {
        let path = self.path.ok_or(Failure::Usage)?;
        match (self.evidence, self.trust) {
            (Some(evidence), Some(trust)) => Ok(Command::Run(
                action,
                Inputs {
                    path,
                    evidence,
                    trust,
                },
            )),
            (None, None) if action == Action::Explain => Ok(Command::Withheld),
            _ => Err(Failure::Usage),
        }
    }
}

pub(crate) fn parse(raw: Vec<OsString>) -> Result<Command, Failure> {
    let mut args = raw
        .into_iter()
        .filter(|part| part != "--human" && part != "--humanize")
        .peekable();
    let first = args.next().ok_or(Failure::Usage)?;
    let name = first.to_str().ok_or(Failure::Usage)?;
    match name {
        "--schema" if args.peek().is_none() => return Ok(Command::Schemas),
        "--help" | "-h" if args.peek().is_none() => return Ok(Command::Help(None)),
        _ => (),
    }
    let action = Action::parse(name)?;
    if args.peek().is_some_and(|x| x == "--help" || x == "-h") {
        return if args.nth(1).is_none() {
            Ok(Command::Help(Some(action)))
        } else {
            Err(Failure::Usage)
        };
    }
    Options::parse(args)?.finish(action)
}
