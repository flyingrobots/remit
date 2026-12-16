# Offline decisions

These checks run in `remit/tests/offline.rs`. From `remit/`, run `cargo test --offline --locked --test offline` after fetching the locked dependencies. The generated cases use seed 29.

| ID | Case | Oracle | Passing evidence |
| --- | --- | --- | --- |
| R1 | Replay the example | [Root byte vector](../../../tests/root.hex) | `independent_root_bytes`, `replay_from_separate_observer` |
| R2 | Withdraw the only known route | Denied with coverage, Underdetermined without it | `covered_withdrawal_denies`, `withdrawal_without_inventory_stays_open` |
| R3 | Leave standing open or dispute it | Open and Conflict remain distinct | `closed_routes_with_unknown_standing`, `decisive_conflict` |
| R4 | Alter an input, version or limit | A host error differs from exhausted evaluation | `ambiguous_request_rejected_even_when_pinned`, `unsupported_version`, `bounded_delivery`, `exhaustion_remains_a_judgment` |
| R5 | Restrict the projection | Reveal only what the observer may see | `occurrence_projection`, `verdict_projection`, `restricted_hides_existence`, `forged_judgment_fails_before_projection` |
| R5a | Read a judgment encoded as an object | Reject the decision and withhold the projection | `decision_judgment_requires_a_string` |
| R6 | Vary bytes and fuel | Reconstruct genuine records and reject altered evidence | `changed_evidence_never_replays`, `arbitrary_record_requires_reconstruction`, `replay_with_variable_fuel` |
| R7 | Swap equivalent inputs or policies | Distinguish exact bytes and isolate the projection | `repinned_fuel_cannot_relabel_an_existing_delivery`, `projection_requires_a_literal_name` and the `Pinned` compile-fail example |
| R8 | Supply object aliases for names | Require a string for each named input | `permission_requires_a_name`, `evidence_requires_a_truth_name`, `checkpoint_requires_a_boundary_name` |

_Table 1. The [public tests](../../../remit/tests/offline.rs) compare behavior at the Rust API._
