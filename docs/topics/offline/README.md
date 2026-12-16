# Evaluate and replay a decision in Rust

A trusted host can check a proposed action at a fixed point in history. An independent observer can reproduce the decision with the original evidence and separately obtained trust inputs. No service needs to be running.

## Try the example

From the repository root, use Rust 1.100.1 with Cargo. The first command downloads the locked dependencies. The second runs the [Rust example](../../../remit/src/lib.rs) offline.

```sh
cargo fetch --locked --manifest-path remit/Cargo.toml
cargo test --offline --locked --manifest-path remit/Cargo.toml --doc
```

_Listing 1. The example verifies an Authorized decision. Cargo reports two passing documentation tests._

A Rust project can depend on the local package at `remit/`. Set the path relative to the consuming project. The following entry assumes two sibling checkouts.

```toml
[dependencies]
remit = { path = "../remit/remit", default-features = false }
```

_Listing 2. A local library dependency for a checkout named `remit`. Disabling the CLI feature leaves out the native Parley-vous runtime._

## Choose the trust boundary

Use `remit::host` to implement the existing `Verifier` port when your application already authenticates records. Supply the evidence to `EvaluationV1::load`. Call `evaluate` for a new receipt or `verify` for an exact replay. The host owns the rule for choosing issuers, registers, historical ends and applicable withdrawals.

Use `remit::Pinned` when a trusted operator has already approved these exact input files for offline replay. It checks their bytes against SHA-256 digests the operator obtained independently. Anyone who can replace the trust file can change the premises and disclosure policy. Keep that file outside the producer’s control. Computing both digests from an untrusted delivery proves nothing about its authority.

| Input | Contract | Maximum bytes |
| --- | --- | ---: |
| [Trust](../../../remit/examples/offline/trust.json) | `remit.trust.v1` binds both exact file digests and the observer projection. | 4,096 |
| [Request](../../../remit/examples/offline/request.json) | `remit.request.v1` states the actor, represented principal, permission, scope, optional delegation payload and subject. | 8,192 |
| [Snapshot](../../../remit/examples/offline/evidence/snapshot.json) | `remit.snapshot.v1` fixes the policy, cut, boundary, profile, coverage, limits and up to 256 facts. | 65,536 |
| Private receipt | `remit.decision` version 1.0.0 carries the original request text, snapshot digest, judgment, identity and canonical bytes. | 327,680 |

_Table 1. All inputs use UTF-8 JSON. Digests use 64 lowercase hexadecimal digits. Even whitespace in a pinned file counts._

## Supply a snapshot

The [input definitions](../../../remit/src/input.rs) map to the [reference fields](../../../src/lib.rs). Use literal JSON strings for permissions, evidence values and boundaries. Use unsigned 64-bit integers for identifiers and masks. Preserve exact integers when producing JSON. The host assigns meanings to local identifiers and resource bits. The permission bits are Propose 1, Submit 2, Apply 4 and Delegate 8. A Delegate request requires the recipient, rights and remaining depth in its payload.

The adapter asks a new question at the supplied cut. It has no retained admission or graph observation. Use your own verifier for those inputs. A `Right` records a root or delegation. A `Withdraw` records a withdrawal, its jurisdiction, scope and effective position. Every fact needs a distinct identifier after exact duplicates collapse. The reference port applies its own size and fuel limits.

The operator must establish the following premises before approving the snapshot.

- `closed` says the list of potentially sufficient routes is complete. A known route can still have `Open` standing.
- `clearance` accounts for global prohibitions.
- Check withdrawal coverage for each link in every listed route at the selected cut. Include applicable withdrawals. If coverage is unknown and the link could still stand, set its `standing` to `Open`. Keep `closed` true when the route list is complete.
- `fresh` covers the selected historical cut for this use.
- `submission` concerns the matching submission for Apply.

The four evidence values are `Yes`, `No`, `Open` and `Conflict`. A withdrawal can settle one route while a second route remains unknown. [The regression tests](../../../remit/tests/offline.rs) show why that distinction changes the answer.

## Handle the result

`Pinned::evaluate` produces a privileged decision. `Decision::to_json` saves it. A second host calls `Pinned::verify` with the saved record and original snapshot. Verification compares every envelope field to the reconstructed decision. The envelope records the exact snapshot digest separately because two inputs can normalize to the same decision. The receipt never substitutes for the original snapshot. An exhausted output budget can leave only a compact commitment. A verified Denied receipt remains a denial. Invalid input returns an error. Insufficient evidence can produce Underdetermined. A decisive contradiction can produce Inconsistent.

Keep raw evidence and receipts private. Call `Pinned::explain` for the intended recipient. Verdict reveals only the judgment. Occurrence returns `Reported`. Restricted, missing and unverifiable deliveries return `WITHHELD`. The host still controls file access, timing and transport.

> Reading a receipt must never restore the power to act.
