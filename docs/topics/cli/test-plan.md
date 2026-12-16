# Terminal workflow

Run `cargo test --offline --locked --test cli` from `remit/`.

| ID | Case | Oracle | Status |
| --- | --- | --- | --- |
| C1 | Save and verify a receipt | Independent Root digest | Planned |
| C2 | Missing trust or altered record | Withhold the explanation | Planned |
| C3 | Invalid invocation or file | Typed error and nonzero exit | Planned |
| C4 | Machine output | Published JSON Schemas | Planned |
| C5 | Human output | Both flags select the same prose | Planned |

_Table 1. Each case runs the binary in a separate process._
