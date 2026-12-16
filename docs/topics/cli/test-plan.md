# Terminal workflow

From `remit/`, run `cargo test --offline --locked --test cli --test native` after fetching the locked dependencies. The [tests](../../../remit/tests/cli.rs) invoke the compiled binary in separate processes. The schema validator runs only in tests.

| ID | Case | Oracle | Passing evidence |
| --- | --- | --- | --- |
| C1 | Save and verify | Independent Root identity | `trusted_operator_can_save_verified_bytes` |
| C2 | Limit an observer | Missing authority and fabricated judgments never disclose a verdict | `no_trust_no_existence_oracle`, `claimed_judgment_is_never_disclosed`, `explain_uses_only_permitted_projection` |
| C3 | Bad input, changed record or invocation | Typed error, nonzero exit and no result | `a_single_changed_receipt_fails_verification`, `a_later_snapshot_cannot_replace_the_original`, `bounded_file_reader`, `duplicate_trust_option_fails` |
| C4 | Machine output | Published schemas validate each type | `schemas_describe_themselves`, `help_lists_success_and_error_schemas` |
| C5 | Human output | Both flags select the same prose | `human_switch_and_alias` |
| C6 | Compare access levels | No projection exceeds its policy | `observer_can_learn_only_occurrence`, `restricted_is_identical_to_missing` |
| C7 | Vary file bytes and flags with seed 30 | Invalid files cannot disclose a decision and unknown options fail | `arbitrary_short_file_cannot_establish_a_record`, `unknown_options_never_select_an_operation` |
| C8 | Read every help line | Root schemas match the published set | `root_help_includes_the_published_contracts` |
| C9 | Pad a valid receipt to its exact byte limit and one byte over | Accept the boundary and withhold above it | `exact_byte_limit_accepts_a_valid_document_only_through_the_cap` |
| C10 | Compare the declaration and parser with the Wesley manifest | Both SHA-256 digests match | `wesley_provenance_matches_the_declaration_and_parser` |
| C11 | Vary argument order and file names | Identical result fields for identical files, including non-UTF-8 names on Linux | `paths_can_follow_options_and_contain_equals`, `native_paths_survive_argument_parsing` |
| C12 | Pass only one pin or use an invalid command | Paired options fail with exit 2 and invalid startup with exit 3 | `reject_partial_pins_and_unsupported_syntax` |

_Table 1. Successful verification concerns a receipt. An invocation has no power to carry out the requested action._

## Native writer

The [native tests](../../../remit/tests/native.rs) run the binary in a temporary operator directory with an isolated environment. Table 2 lists the checks at this boundary.

| Case | Passing evidence |
| --- | --- |
| Read the execution receipt with Parley-vous, reject it as a private decision and replay the actual decision | `native_run_and_private_decision_are_distinct` |
| Leave private files alone on a dry run or collision | `dry_run_and_collision_preserve_operator_files` |
| Discover the projection through the native writer | `discovery_declares_a_generated_projection` |
| Distinguish an encoded operand from a literal attached option | `attached_output_cannot_alias_an_encoded_operand` |
| Validate the standalone version response | `version_control_uses_the_generated_message` |
| Select a wire schema by its published identity and version | `schemas_describe_themselves` |
| Save to a literal name that resembles a dash-prefixed Linux path | `dashed_marker_is_a_distinct_path` |
| Leave an extra JSON Schema beside the generated files | The message generator’s `check` command reports the unexpected file and leaves it intact |

_Table 2. Runtime checks complement both read-only [regeneration checks](README.md#generate-the-contracts)._

## Message generator

Planned. Run the same cases through the compiled Rust generator in a temporary tree, including a clean check that must leave file modification times intact. Run the product tests without the research checkout and verify the original fixture paths in a staged copy.

The [diagnostic tests](../../../tools/messages/test_diagnostics.py) build the generator once in a temporary copy with the checkout’s Rust toolchain file. From the repository root, run `cargo fetch --locked --manifest-path tools/messages/Cargo.toml`, then `python3 -BS -m unittest -v tools.messages.test_diagnostics` with Python 3.11 or later.

The tests check exit status and repository-relative paths for a missing schema, stale Rust binding, extra schema, unreadable schema, missing declaration and failed write. They compare file contents before and after each check. The regeneration test compares every output with the files copied from the current checkout.

`test_missing_schema_directory` removes the entire schema directory. It verifies that `check` leaves it absent and `generate` recreates the directory and its original contents.

The generator locates its inputs relative to the manifest it compiled with. CI checks that the test builds stay inside the temporary copy even when the caller supplies Cargo target and build directories.
