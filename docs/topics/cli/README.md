# Check a decision from the terminal

Two records answer two different questions. A Parley-vous receipt records what the program did. A private Remit decision contains the request and canonical bytes an operator can verify against independent evidence. Reading either record grants no authority.

## Run the example

Use Rust 1.100.1 and Cargo on macOS or Linux. Start at the repository root. The first build fetches locked dependencies. The binary runs locally without a service.

```sh
(
    set -eu
    cargo build --locked --release --manifest-path remit/Cargo.toml
    export PATH="$PWD/remit/target/release:$PATH"
    inputs="$PWD/remit/examples/offline"
    umask 077
    work="$(mktemp -d)"
    printf 'Operator directory %s\n' "$work" >&2
    cd "$work"
    remit evaluate "$inputs/request.json" --evidence "$inputs/evidence" \
        --trust "$inputs/trust.json" --out decision.json > run.jsonl
    remit verify decision.json --evidence "$inputs/evidence" \
        --trust "$inputs/trust.json" --human
    remit explain decision.json --human
    remit explain decision.json --evidence "$inputs/evidence" \
        --trust "$inputs/trust.json" --human
)
```

_Listing 1. Save a decision in a fresh private directory and replay it with the [example trust file](../../../remit/examples/offline/trust.json). The directory also holds a copy of the evaluation stream. Keep it private._

```text
Verified receipt 02cea3ef1a5fba70202f36d6489549cc9a820d5ee0e41d631d02ab5e1fd2a46c
Authorized at the supplied cut. No grant issued.
WITHHELD
Authorized
```

_Listing 2. The decision matches the [Root identity](../../../tests/root.hex). The first explanation has no observer policy. The second uses the example’s Verdict projection._

## Decide what to disclose

The operator controls the input paths and supplies the trust file independently. The evidence directory holds a regular file named `snapshot.json`. The [Rust input guide](../offline/README.md#choose-the-trust-boundary) describes the limits and trust assumptions.

| Operation | Result | Meaning |
| --- | --- | --- |
| `evaluate REQUEST --evidence DIR --trust FILE [--out FILE]` | [Evaluation](../../../schemas/evaluation.json) | The evaluator reached one of the four judgments. The result includes the decision identity and whether a file was saved. |
| `verify DECISION --evidence DIR --trust FILE` | [Verification](../../../schemas/verification.json) | The independent replay matched the saved [private decision](../../../schemas/decision.json). A denial can verify successfully. |
| `explain DECISION [--evidence DIR --trust FILE]` | [Explanation](../../../schemas/explanation.json) | Only the permitted projection is returned. Give the observer that projection alone. |

_Table 1. An exit status describes the operation. No operation carries out the proposed action._

With neither option, `explain` returns `WITHHELD` without opening the decision. Supplying only one option is an error. With both, missing files, rejected inputs and restricted access give the same projection. Use privileged `verify` to investigate a mismatch. The tool does not conceal filesystem access or timings from a local operator.

`--out` creates a new file with permissions at most `0600`. Choose a private directory. Existing files are refused. A failed write can leave a partial file. Check the exit status and verify the decision before using it. With `--dry-run`, evaluation still checks the inputs and records the run, but skips the private file.

## Read a run

Parley-vous starts the machine stream with `run`. The bootstrap record names the execution receipt in `paths.receipt`. A successful evaluation emits a `result` with schema `remit.evaluation`, then `end`. Read JSON Lines on both streams. Check `_schema.id` and `_schema.version` on each line. Use `--human` or `--humanize` for prose.

Protect the execution receipt. It includes the arguments, resolved file paths and result. A filename itself can disclose information. Keep secrets out of arguments. Remit never sends the private request or canonical bytes to the writer. The invocation identity describes the arguments. Use the decision identity and the independently pinned inputs to check a particular history.

```sh
remit/target/release/remit --schema
remit/target/release/remit verify --help
remit/target/release/remit --version
```

_Listing 3. Inspect the native catalogue, command-specific contracts and standalone [version message](../../../schemas/version.json). Discovery creates an invocation receipt. The version query runs without one._

Application errors go to standard error. Exit 1 means an operation failed. Exit 2 covers unpaired explanation options. Exit 3 signals a startup failure, including an invalid command. Exit 4 signals a writer or lifecycle failure. A broken stream can prevent a complete message.

## Generate the contracts

The [command declaration](../../../remit/cli/remit.graphql) defines the arguments and effects. The [message declaration](../../../remit/cli/messages.graphql) defines the result bodies, version message and private decision. The [generator](../../../tools/messages/src/main.rs) lowers the SDL with Wesley and calls `wesley-parley-vous` for Rust and JSON Schema. It supplies the Remit schema URLs, the writer’s envelope fields and private file constraints. Parley-vous owns the lifecycle, discovery and error schemas.

Use the [pinned Wesley CLI revision](https://github.com/flyingrobots/wesley-cli/tree/d64d694da7705982029a820ee00281ed28ab339c) in a sibling checkout named `wesley-cli`. From the Remit repository root run Listing 4.

```sh
(
    set -eu
    cargo build --locked --manifest-path ../wesley-cli/Cargo.toml \
        -p wesley-cli-bin --target-dir target/wesley
    target/wesley/debug/wesley-cli generate remit/cli/remit.graphql \
        --target rust --parley-vous --out-dir remit/cli/generated
    cargo run --locked --manifest-path tools/messages/Cargo.toml -- generate
    target/wesley/debug/wesley-cli check remit/cli/remit.graphql \
        --target rust --parley-vous --out-dir remit/cli/generated
    cargo run --locked --manifest-path tools/messages/Cargo.toml -- check
    cargo test --locked --manifest-path remit/Cargo.toml
)
```

_Listing 4. To check an existing checkout, skip the two generation commands. The [CI workflow](../../../.github/workflows/product.yml) checks both sets of outputs._

If the message check reports a missing or stale file, run the regeneration command it prints from the repository root. It recreates `schemas/` if needed. Review the diff and run the check again. For a read or write failure, fix the reported filesystem problem first. The generator leaves unexpected schemas in place for you to review.

Commit the SDL with the [parser](../../../remit/cli/generated/cli.rs), its [provenance](../../../remit/cli/generated/cli.provenance.json), the [Rust messages](../../../remit/cli/messages.rs) and the generated schemas. The [test plan](test-plan.md) covers disclosure, replay and the native run lifecycle.
