# Save and verify a decision offline

Use `remit` to check a historical decision on your own machine. You need the receipt, the original evidence and an independent basis for trusting the inputs. This guide uses the [example request](../../../remit/examples/offline/request.json) and synthetic evidence shipped with the repository.

## Run the example

Start in the repository root with Rust 1.100.1. Cargo downloads the locked dependencies on the first build. The binary itself works offline.

```sh
(
    set -eu
    cargo build --locked --release --manifest-path remit/Cargo.toml
    export PATH="$PWD/remit/target/release:$PATH"
    cd remit/examples/offline
    umask 077
    work="$(mktemp -d)"
    remit evaluate request.json --evidence evidence --trust trust.json > "${work:?}/receipt.json"
    printf 'Saved %s/receipt.json\n' "$work" >&2
    remit verify "${work:?}/receipt.json" --evidence evidence --trust trust.json --human
    remit explain "${work:?}/receipt.json" --human
    remit explain "${work:?}/receipt.json" --evidence evidence --trust trust.json --human
)
```

_Listing 1. Save an operator’s private record, check it and request two different views. The subshell prints the saved path on standard error and stops on failure. It leaves the example files untouched._

```text
Verified receipt 02cea3ef1a5fba70202f36d6489549cc9a820d5ee0e41d631d02ab5e1fd2a46c
Authorized at the supplied cut. No grant issued.
WITHHELD
Authorized
```

_Listing 2. Standard output from the example. Verification reproduces the original [Root identity](../../../tests/root.hex). The first explanation lacks an observer policy. The second uses the example’s Verdict projection._

## Choose who sees what

`evaluate` and `verify` are privileged local operations. Run them only where the caller may read the original facts. Protect the output of `evaluate` as carefully as the evidence. A recipient who already has the private receipt can inspect its contents directly.

`explain` produces a projection for an observer. The host chooses the trust file and controls the paths. Give the observer only the output. Never expose the private files or let a remote caller choose policy. Without the two options, the command withholds even the existence of a receipt. With both options it checks the evidence before returning a permitted view.

| Command | Result on standard output | Meaning of exit 0 |
| --- | --- | --- |
| `evaluate REQUEST --evidence DIR --trust FILE` | Private [decision](../../../schemas/decision.json) | The evaluator produced one of the four judgments. |
| `verify RECEIPT --evidence DIR --trust FILE` | [Verification](../../../schemas/verification.json) | The receipt matches the historical reconstruction. |
| `explain RECEIPT [--evidence DIR --trust FILE]` | [Explanation](../../../schemas/explanation.json) | The host returned a projection, possibly WITHHELD. |

_Table 1. A matching denial verifies successfully. No exit status grants authority._

## Use your own evidence

The directory must contain a regular file named `snapshot.json`. The [Rust input guide](../offline/README.md#choose-the-trust-boundary) describes each field and byte limit. The [example trust file](../../../remit/examples/offline/trust.json) contains SHA-256 digests of the exact request and snapshot files plus the projection. Obtain these values through a channel you trust independently of the producer. Reformatting either input changes its digest.

Keep the original snapshot and the trust inputs for the historical cut. The receipt embeds the original request text and identifies the snapshot. A compact receipt can omit the detailed transcript. Supply the original snapshot even if the latest policy happens to give the same answer.

## Integrate with a shell

Machine output uses one JSON object per line. Check the exit status before consuming a saved record. A failed command may leave an empty or incomplete redirected file. Use a fresh private destination for each evaluation. Avoid redirecting output over any input.

```sh
remit/target/release/remit --schema
remit/target/release/remit verify --help
remit/target/release/remit --help --human
```

_Listing 3. From the repository root, inspect all six schemas through the [schema envelope](../../../schemas/schema.json), the verification command and its applicable schemas, then human help._

Use `--human` or `--humanize` for prose. The human summary omits the private receipt. Use machine output when you need a replayable file. The `--schema` command always returns JSON Lines.

Exit 2 indicates incorrect arguments. Exit 1 signals a read, input, verification, evaluation or output failure. Machine errors use the [error schema](../../../schemas/error.json) on standard error. A broken stream or abrupt termination can prevent a complete message. Do not infer permission from missing output.

For `explain`, missing files, rejected inputs and restricted access give the same WITHHELD projection. Use privileged `verify` to investigate a mismatch. The tool does not conceal filesystem access or timings from a local operator.

## Change the command line

Edit [the Wesley declaration](../../../remit/cli/remit.graphql) to change a command, positional argument or file option. The binary uses the [generated Rust parser](../../../remit/cli/generated/cli.rs) and each command’s declared intent for help. Building and running Remit requires no Wesley installation.

The [adapter](../../../remit/src/arguments.rs) keeps native paths intact. It requires separate option values and enforces the pair on `explain`. Supply both options or omit both. Supplying only one is a usage error. Remit owns the global output controls, the [JSON Lines schema envelope](../../../schemas/schema.json) and the decision to disclose a projection.

For regeneration, use [the Wesley CLI revision pinned in CI](https://github.com/flyingrobots/wesley-cli/tree/d64d694da7705982029a820ee00281ed28ab339c) in a sibling checkout named `wesley-cli`. From the Remit repository root, run Listing 4.

```sh
(
    set -eu
    cargo build --locked --manifest-path ../wesley-cli/Cargo.toml \
        -p wesley-cli-bin --target-dir target/wesley
    target/wesley/debug/wesley-cli generate remit/cli/remit.graphql \
        --target rust --out-dir remit/cli/generated
    target/wesley/debug/wesley-cli check remit/cli/remit.graphql \
        --target rust --out-dir remit/cli/generated
    cargo test --locked --manifest-path remit/Cargo.toml --test cli
)
```

_Listing 4. Regenerate the parser and its [provenance](../../../remit/cli/generated/cli.provenance.json) together. To verify an existing checkout, skip the generation step. The [Wesley CI job](../../../.github/workflows/replay.yml) runs the read-only check._

Commit the declaration, parser and provenance together. Keep the generated bytes intact. Run the [CLI test plan](test-plan.md) to check compatibility with existing callers.
