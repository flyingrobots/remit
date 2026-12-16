//! Local, privileged file adapter for Remit. The binary never issues a grant.
#![forbid(unsafe_code)]
#![deny(clippy::print_stdout, clippy::print_stderr, clippy::exit)]

mod arguments;

// Preserve the generator's exact bytes for wesley-cli check.
#[rustfmt::skip]
#[expect(
    unreachable_pub,
    clippy::allow_attributes_without_reason,
    clippy::collapsible_if,
    clippy::doc_markdown,
    clippy::explicit_auto_deref,
    clippy::manual_find,
    clippy::question_mark,
    clippy::too_many_lines,
    reason = "Wesley emits a standalone public API into a private module"
)]
#[path = "../cli/generated/cli.rs"]
mod cli;
mod messages;

use arguments::{Command, Inputs};
use remit::{Error, Pinned, limits};
use std::{
    fs::File,
    io::{self, Read, Write},
    path::Path,
    process::ExitCode,
};

enum Failure {
    Usage,
    Read(io::Error),
    Input(Error),
    Encoding,
    Write,
}

impl From<Error> for Failure {
    fn from(e: Error) -> Self {
        Self::Input(e)
    }
}

fn read(path: &Path, limit: usize) -> Result<Vec<u8>, Failure> {
    // Opening a named pipe can wait for a writer. Reject special paths first.
    if !path.metadata().map_err(Failure::Read)?.is_file() {
        return Err(Failure::Read(io::ErrorKind::InvalidInput.into()));
    }
    let file = File::open(path).map_err(Failure::Read)?;
    if !file.metadata().map_err(Failure::Read)?.is_file() {
        return Err(Failure::Read(io::ErrorKind::InvalidInput.into()));
    }
    let size = u64::try_from(limit).map_err(|_| Error::Oversized)?;
    let mut data = Vec::new();
    file.take(size.saturating_add(1))
        .read_to_end(&mut data)
        .map_err(Failure::Read)?;
    if data.len() > limit {
        return Err(Error::Oversized.into());
    }
    Ok(data)
}

fn select(files: &Inputs) -> Result<(Pinned, Vec<u8>), Failure> {
    let host = Pinned::load(&read(&files.trust, limits::TRUST)?)?;
    let snapshot = read(&files.evidence.join("snapshot.json"), limits::SNAPSHOT)?;
    Ok((host, snapshot))
}

fn project(files: &Inputs) -> Result<&'static str, Failure> {
    let (host, snapshot) = select(files)?;
    let record = read(&files.path, limits::RECEIPT)?;
    Ok(host.explain(&record, &snapshot))
}

fn run(command: Command, human: bool) -> Result<Vec<u8>, Failure> {
    match command {
        Command::Help(topic) => messages::help(topic, human),
        Command::Schemas => messages::schemas(None),
        Command::Withheld => messages::explanation("WITHHELD", human),
        Command::Explain(files) => {
            // This observer must not learn if a private input was absent or rejected.
            let answer = project(&files).unwrap_or("WITHHELD");
            messages::explanation(answer, human)
        }
        Command::Evaluate(files) => {
            let (host, snapshot) = select(&files)?;
            let input = read(&files.path, limits::REQUEST)?;
            let decision = host.evaluate(&input, &snapshot)?;
            messages::decision(&decision, human)
        }
        Command::Verify(files) => {
            let (host, snapshot) = select(&files)?;
            let record = read(&files.path, limits::RECEIPT)?;
            let decision = host.verify(&record, &snapshot)?;
            messages::verification(&decision, human)
        }
    }
}

fn emit(mut stream: impl Write, bytes: &[u8]) -> Result<(), Failure> {
    stream
        .write_all(bytes)
        .and_then(|()| stream.write_all(b"\n"))
        .and_then(|()| stream.flush())
        .map_err(|_| Failure::Write)
}

fn main() -> ExitCode {
    let mut args: Vec<_> = std::env::args_os().skip(1).collect();
    let count = args.len();
    args.retain(|x| x != "--human" && x != "--humanize");
    let human = args.len() != count;
    let result = arguments::parse(&args)
        .and_then(|c| run(c, human))
        .and_then(|bytes| emit(io::stdout().lock(), &bytes));
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            let code = if matches!(err, Failure::Usage) { 2 } else { 1 };
            let line = messages::failure(&err, human);
            let _ = emit(io::stderr().lock(), &line);
            ExitCode::from(code)
        }
    }
}
