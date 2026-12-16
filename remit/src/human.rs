//! Present already-scrubbed Parley-vous records to a terminal user.
use parley_vous::bridge::{HookAction, HookContract, HookReply, HookRequest};
use serde_json::Value;

pub(crate) fn render(request: &HookRequest) -> HookReply {
    let row = &request.record;
    let field = |key: &str| row.get(key).and_then(Value::as_str).unwrap_or_default();
    let text = match field("event") {
        "result" if row.contains_key("projection") => Some(format!("{}\n", field("projection"))),
        "result" if row.contains_key("verified") => Some(format!(
            "Verified receipt {}\n{} at the supplied cut. No grant issued.\n",
            field("id"),
            field("judgment")
        )),
        "result" => Some(format!(
            "{} at the supplied cut. No grant issued.\n",
            field("judgment")
        )),
        "command" => Some(format!("remit {}\n", field("intent"))),
        "schema" => Some(format!("Schema {} {}\n", field("id"), field("version"))),
        "error" => Some(format!("{}\n", field("problem"))),
        _ => None,
    };
    HookReply {
        contract: HookContract::HumanV1,
        action: if text.is_some() {
            HookAction::Render
        } else {
            HookAction::DefaultProse
        },
        text,
        record: None,
        diagnostic: None,
    }
}
