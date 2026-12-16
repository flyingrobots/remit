# Terminal workflow

From `remit/`, run `cargo test --offline --locked --test cli` after fetching the locked dependencies. The [tests](../../../remit/tests/cli.rs) invoke the compiled binary in separate processes. The schema validator runs only in tests.

| ID | Case | Oracle | Passing evidence |
| --- | --- | --- | --- |
| C1 | Save and verify | Independent Root identity | `trusted_operator_can_save_verified_bytes` |
| C2 | Limit an observer | Missing authority and fabricated judgments never disclose a verdict | `no_trust_no_existence_oracle`, `claimed_judgment_is_never_disclosed`, `explain_uses_only_permitted_projection` |
| C3 | Bad input, changed record or invocation | Typed error, nonzero exit and empty standard output | `a_single_changed_receipt_fails_verification`, `a_later_snapshot_cannot_replace_the_original`, `bounded_file_reader`, `duplicate_trust_option_fails` |
| C4 | Machine output | Published schemas validate each type | `schemas_describe_themselves`, `help_lists_success_and_error_schemas` |
| C5 | Human output | Both flags select the same prose | `human_switch_and_alias` |

_Table 1. Successful verification concerns a receipt. An invocation has no power to carry out the requested action._
