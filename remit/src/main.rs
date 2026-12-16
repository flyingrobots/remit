//! Local, privileged file adapter for Remit. The binary never issues a grant.
#![forbid(unsafe_code)]
#![deny(clippy::print_stdout, clippy::print_stderr, clippy::exit)]

mod arguments;

// Preserve the generator's exact bytes for wesley-cli check.
#[rustfmt::skip]
#[expect(
    unreachable_pub,
    dead_code,
    clippy::similar_names,
    clippy::collapsible_if,
    clippy::doc_markdown,
    clippy::explicit_auto_deref,
    clippy::manual_find,
    clippy::question_mark,
    clippy::too_many_lines,
    reason = "Wesley emits a full public API into a private module"
)]
#[path = "../cli/generated/cli.rs"]
mod cli;
mod human;
mod messages;

use arguments::Invocation;
use parley_vous::bridge::{EmitRequest, HumanRenderer, RECORD_WRITTEN, Route};
use parley_vous::{Adapter, AdapterError};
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

fn select(evidence: &Path, trust: &Path) -> Result<(Pinned, Vec<u8>), Failure> {
    let host = Pinned::load(&read(trust, limits::TRUST)?)?;
    let snapshot = read(&evidence.join("snapshot.json"), limits::SNAPSHOT)?;
    Ok((host, snapshot))
}

fn project(file: &Path, evidence: &Path, trust: &Path) -> Result<&'static str, Failure> {
    let (host, snapshot) = select(evidence, trust)?;
    let record = read(file, limits::RECEIPT)?;
    Ok(host.explain(&record, &snapshot))
}

fn save(path: &Path, bytes: &[u8]) -> Result<(), Failure> {
    use std::os::unix::fs::OpenOptionsExt;
    let mut file = File::options()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)
        .map_err(|_| Failure::Write)?;
    file.write_all(bytes)
        .and_then(|()| file.sync_all())
        .map_err(|_| Failure::Write)
}

fn run(
    invocation: &Invocation,
    args: cli::CliArgs,
    dry_run: bool,
) -> Result<messages::Record, Failure> {
    match args {
        cli::CliArgs::Evaluate(args) => {
            let (host, snapshot) = select(
                invocation.path(&args.evidence),
                invocation.path(&args.trust),
            )?;
            let input = read(invocation.path(&args.request), limits::REQUEST)?;
            let decision = host.evaluate(&input, &snapshot)?;
            let out = args.out.filter(|_| !dry_run);
            if let Some(path) = &out {
                save(invocation.path(path), &decision.to_json()?)?;
            }
            messages::evaluation(&decision, out.is_some())
        }
        cli::CliArgs::Verify(args) => {
            let (host, snapshot) = select(
                invocation.path(&args.evidence),
                invocation.path(&args.trust),
            )?;
            let record = read(invocation.path(&args.receipt), limits::RECEIPT)?;
            messages::verification(&host.verify(&record, &snapshot)?)
        }
        cli::CliArgs::Explain(args) => {
            let answer = match (args.evidence, args.trust) {
                (None, None) => "WITHHELD",
                (Some(dir), Some(pins)) => project(
                    invocation.path(&args.receipt),
                    invocation.path(&dir),
                    invocation.path(&pins),
                )
                .unwrap_or("WITHHELD"),
                _ => return Err(Failure::Usage),
            };
            messages::explanation(answer)
        }
    }
}

fn dispatch(
    api: &mut Adapter,
    handle: u32,
    result: Result<messages::Record, Failure>,
) -> Result<u8, AdapterError> {
    let (record, route, status) = match result {
        Ok(value) => (value, Route::Stdout, 0),
        Err(error) => (
            messages::failure(&error),
            Route::Stderr,
            if matches!(error, Failure::Usage) {
                2
            } else {
                1
            },
        ),
    };
    let emitted = api.emit(
        handle,
        &EmitRequest {
            record,
            route,
            receipt_extra: None,
        },
    )?;
    Ok(if emitted.outcome.code == RECORD_WRITTEN {
        status
    } else {
        1
    })
}

fn execute() -> Result<u8, Failure> {
    let invocation = Invocation::new(std::env::args_os().skip(1));
    let flags = cli::strip_writer_flags(&invocation.tokens).flags;
    let tool = messages::tool().ok_or(Failure::Encoding)?;
    let mut adapter = Adapter::with_callbacks::<std::convert::Infallible>(|_, request| {
        Ok(human::render(&request))
    })
    .map_err(|_| Failure::Encoding)?;
    let render = |config: &mut parley_vous::bridge::StartConfiguration| {
        if flags.human {
            config.human_renderer = Some(HumanRenderer {
                slot: 1,
                verbatim: Some(true),
            });
        }
    };
    let outcome = match cli::prepare_run(&invocation.tokens) {
        cli::PreparedRun::Invoke {
            args, mut config, ..
        } => {
            render(&mut config);
            adapter
                .run(&tool, &config, |api, handle| {
                    dispatch(api, handle, run(&invocation, args, flags.dry_run))
                })
                .map(cli::RunOutcome::Handled)
        }
        cli::PreparedRun::Discovery { mut config } => {
            render(&mut config);
            adapter
                .run(&tool, &config, |_, _| Ok(0))
                .map(cli::RunOutcome::Handled)
        }
        cli::PreparedRun::Version { version } => {
            let mut out = io::stdout().lock();
            if flags.human {
                writeln!(out, "remit {version}").map_err(|_| Failure::Write)?;
            } else {
                let body = remit::messages::Version {
                    schema: remit::messages::SchemaRef {
                        id: remit::messages::Version::SCHEMA_ID.into(),
                        version: remit::messages::Version::SCHEMA_VERSION.into(),
                    },
                    event: "version".into(),
                    version: version.into(),
                };
                serde_json::to_writer(&mut out, &body).map_err(|_| Failure::Write)?;
                writeln!(out).map_err(|_| Failure::Write)?;
            }
            return Ok(0);
        }
        cli::PreparedRun::StartupFailed { .. } => {
            // Let the generated binding stamp and route the native startup error.
            cli::run_with_adapter(&mut adapter, &tool, &invocation.tokens, |_, _, _, _| Ok(3))
        }
    }
    .map_err(|_| Failure::Write)?;
    Ok(outcome.exit_status())
}

fn main() -> ExitCode {
    ExitCode::from(execute().unwrap_or(4))
}
