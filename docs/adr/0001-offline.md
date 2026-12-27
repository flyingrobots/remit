# 0001. Keep the offline host separate from the evaluator

Proposed for v0.1 on 2026-12-16.

## Context

The original evaluator accepts authenticated materials from a verifier. Its source is part of a [frozen comparison](../../research/study/rulings/baseline.sha256). A JSON parser alone has no jurisdiction to declare an inventory complete.

## Decision

Build the `remit` package in a separate Cargo workspace with a path dependency on the reference library. The existing host port remains available. The offline adapter admits a request and snapshot only when both match exact byte digests supplied independently by the operator. Existing SHA-256 digests serve as local file checks. The host remains responsible for the origin and meaning of its inputs.

Keep the original decision bytes and identity. Wrap them with the request for transport. Re-evaluate the pinned request before trusting any field in a returned record. The host chooses the disclosure projection separately.

## Consequences

The same record works with different observer policies. Reformatting a pinned input invalidates its digest. A digest cannot certify a custodian, an inventory or the freshness of a cut. A live consumer must make its own enforcement decision. No grant, effect or network dependency follows from a replay.

## Appendices

### Colophon

Codex prepared this proposal for review with the Rust library. The existing evaluator and frozen comparisons retain their original contracts.
