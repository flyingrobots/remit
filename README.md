# Remit — By what authority?

**Remit evaluates whether a principal may perform a particular action on someone’s behalf, under a given policy and at a particular point in history.**

Suppose I withdraw the only delegation you can see. A complete register rules out another route. Take away that register and the withdrawal still stands. Can you rule out another route now?

The [portable fixtures](research/portable/source/cases.tsv) ask both questions. The first answer is Denied. The second is Underdetermined. The [Rust evaluator](src/lib.rs) and the [independent Python reader](research/portable/consume.py) must agree on every byte of the decision.

## Check a decision from the terminal

[Run the command line example](docs/topics/cli/README.md) to save a receipt, verify it offline and see how an observer’s policy changes the answer you may disclose. The native CLI uses Parley-vous on macOS and Linux. Build with Rust 1.100.1 and Cargo.

## Use the Rust library

[Run the offline example](docs/topics/offline/README.md) to save a private decision and verify it with independently pinned inputs. Applications with their own evidence adapters can use the existing verifier port through `remit::host`. The [documentation](docs/README.md) describes the trust boundary.

## Check the Rust product

Run the [product workflow](.github/workflows/product.yml) locally from the repository root. For a reduced checkout, keep the root files, `src`, `examples`, `tests`, `remit`, `schemas` and `tools/messages`. These commands need Rust and Cargo. Python and the research tree are optional.

```sh
cargo test --locked --manifest-path remit/Cargo.toml
cargo test --locked --manifest-path tools/messages/Cargo.toml
cargo run --locked --manifest-path tools/messages/Cargo.toml -- check
```

_Listing 1. Test the product and generator, then verify the committed messages and schemas. A stale output makes the final check fail. See the [generator test plan](docs/topics/cli/test-plan.md#message-generator) for recovery._

The separate [research workflow](.github/workflows/replay.yml) needs a full checkout. The [fixture entry point](fixtures/Makefile) forwards existing commands to the research runner. Staging maps the moved inputs back to their historical paths beside a copy of the same Rust evaluator. The published hashes and original reader stay unchanged.

## Run the portable fixtures

From the repository root, with Rust 1.100.1, Make and Python 3.13 installed, run

```sh
cargo fetch --locked
make -C fixtures native SUITE=portable
```

_Listing 2. Fetch the locked crates once. The portable suite runs the Rust tests and compares both readers. It needs no other project._

The final lines of a successful run look like this.

```text
Ran 1 test in 7.343s

OK
```

_Listing 3. The outer runner counts suites. The portable suite compares 1,147 decisions, including 512 finite configurations. Elapsed time varies._

## What does each suite check?

| Suite | Question | Expected result |
| --- | --- | --- |
| `portable` | Can two readers reconstruct the same decision? | The [golden records](tests/base.hex), [finite configurations](research/portable/finite.tsv) and [31 omission controls](research/portable/omissions.tsv) agree. |
| `oracle` | When does contradictory testimony change permission? | The first forecast reproduces [three known errors](research/study/differences.tsv). The revised forecast matches all 1,110 observations and 4,064 limit probes. |
| `invocation` | Can I verify an earlier decision after withdrawal? | Two runs share an invocation key. One grant permits one effect. The [13 observer views](research/invocation/predictions.tsv) distinguish a report from an independent check. |
| `history` | Can a complete inventory still omit a required writer? | The [84 deliveries](research/history/comparison.tsv) match individually and in batches. Withholding one writer makes [two histories](research/history/twins.py) indistinguishable to Remit. |

_Table 1. The [runner](research/fixtures/run.py) checks the original forecast discrepancies before accepting the revised comparison. A new discrepancy fails the suite._

[GitHub Actions](.github/workflows/replay.yml) runs the portable and oracle suites on pull requests and pushes to `main`. The invocation and history suites require the separate checkouts listed below.

Two limits matter when reading the original studies. [C02 and C10](tests/conformance.rs) use the same withdrawn delegation. C10 supplies no independent test of signature renewal. The [original forecast manifest](research/study/forecast-v2.sha256) lists 23 distinct files in 24 entries. It checks `research/study/forecast_v2.py` twice.

### Can two readers agree and still be wrong?

Ask whether the agent could submit at position 1. The observer lacks the register for an alternative path, V. Both historical readers answer Underdetermined. Give them a ruling that excludes V at position 2. Both now answer Denied. What did the officer establish about position 1?

Nothing. The earlier register is still missing.

Run `make -C fixtures native SUITE=oracle` with Git available. The suite checks the [eight predictions](research/study/rulings/forecast.tsv) against the [original results](research/study/rulings/original.tsv) and [corrected results](research/study/rulings/candidate.tsv). Both original readers missed four predictions. Either later ruling changed the earlier answer. Both together suppressed the earlier receipt. A dispute about V also obscured Jim’s independent Apply right.

The [comparison](research/study/rulings/compare_pair.py) applies a [separate correction](research/study/rulings/candidate.patch) in a temporary copy. All four earlier receipts must agree byte for byte. Jim’s right survives either resolution of V. When the officers disagree, the host records Authorized as a diagnostic and issues no receipt. The comparison also checks every historical observation and limit probe again. Only elapsed times may differ.

The partial output `Frozen comparison mismatch` records the three expected errors in the first forecast. Look for the final `OK` and a successful exit.

## Run in Docker

Install Rust 1.100.1, Make, Python 3.13 and jq on the host. Run `cargo fetch --locked` from the repository root once. Both targets stage the locked crates on the host with `cargo vendor --offline` before running the tests.

Use Docker Compose with support for read-only image mounts. The test run used Docker Engine 29.8.2 and Compose 5.5.0.

```sh
make -C fixtures docker SUITE=oracle
make -C fixtures docker SUITE=invocation PARLEY=/path/to/parley-vous CLAIMS=/path/to/contextual-claims
make -C fixtures docker SUITE=history WARP=/path/to/git-warp
make -C fixtures docker PARLEY=/path/to/parley-vous CLAIMS=/path/to/contextual-claims WARP=/path/to/git-warp
```

_Listing 4. Choose one command and substitute your checkout paths. Omitting `SUITE` runs all four suites and requires both optional adapters. Substitute `native` for `docker` to run on the host._

The [Makefile](research/fixtures/Makefile) accepts `PYTHON` to select a Python 3.13 executable. The [staging step](research/fixtures/stage.py) reads the current Rust sources and checks 23 files against the [fixture manifest](research/fixtures/inputs.sha256). It checks six more files against the [rulings manifest](research/fixtures/rulings.sha256). The original oracle also checks its [source pins](research/study/forecast-v2.sha256). A mismatch calls for investigation before changing any expectation.

The Docker target pulls missing tool images by digest. Bun and npm may fetch locked dependencies on the host. The [test container](research/fixtures/compose.yaml) has no network access. It reads the staged inputs through a read-only mount and builds in temporary storage. The limits are two CPUs, 3 GiB of memory, 192 processes and a 1.5 GiB temporary filesystem. The container and temporary files are removed on return. Tool images stay cached.

### Optional adapters

The portable and oracle suites run from a checkout or an unpacked Remit source archive. The other suites also need Git, tar and access to specific commits in separate local checkouts. They are independent of one another.

| Suite | Make variables for local checkouts | Host tools |
| --- | --- | --- |
| `invocation` | `PARLEY` for Parley-vous at `e540b321` and `CLAIMS` for Contextual Claims at `c2c74a3` | Bun 1.4.5 |
| `history` | `WARP` for Git Warp at `2035b262` | Node 26, npm and the Git Warp development dependencies installed for compilation |

_Table 2. The [full revisions](research/fixtures/stage.py) must exist locally. Set the variables to the checkout directories on the make command line. The runner leaves those checkouts in place. Access to the external projects is separate from access to Remit._

The [defaults](research/fixtures/Makefile#L4-L6) are `~/git/parley-vous`, `~/Downloads/contextual-claims` and `~/git/git-warp`, respectively. Relative overrides on `make -C fixtures` resolve from `fixtures/`, including `PYTHON`. Choose a Git Warp checkout you trust. The [history build](research/history/prepare.py) runs the TypeScript compiler from that checkout on the host.

## Where authority comes from

The host acquires and authenticates the evidence. The authority owner specifies which issuers, registers and historical positions count. Remit evaluates the request. The answer can be Authorized, Denied, Underdetermined or Inconsistent. Only an independently authorized issuer can grant a use. The consumer enforces it.

The experiments use synthetic authority. The [invocation fixture](research/invocation/study.ts) models one use with an in-memory handle and one effect with a counter. A receipt establishes what the tool reported. Independent verification requires the original evidence and separately trusted inputs. These tests cannot establish that every ingress checked authority.

> Reading a receipt must never restore the power to act.

## Appendices

### License

[Apache License 2.0](LICENSE)

### Colophon

Codex (GPT-6) prepared this guide on 2026-12-16. Checks covered the fixture runner, Markdown formatting and local links. Human review is pending.
