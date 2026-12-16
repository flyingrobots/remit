//! Generate Remit's typed messages and the schemas used by the native writer.
#![forbid(unsafe_code)]

use serde_json::{Value, json};
use std::{collections::BTreeSet, error::Error, fs, path::Path};
use wesley_parley_vous::{catalog, json_schema, rust};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

fn output(file: &Path, contents: &str, check: bool) -> Result<()> {
    if check {
        if fs::read_to_string(file)? != contents {
            return Err(format!("Stale generated file {}", file.display()).into());
        }
    } else {
        fs::write(file, contents)?;
    }
    Ok(())
}

// Wesley renders the data supplied to emit. Parley-vous validates the whole
// wire record after assigning its own identity, timestamp and sequence.
fn wire(document: &mut json_schema::Document) -> Result<()> {
    let doc = &mut document.value;
    doc["$id"] = json!(format!(
        "https://flyingrobots.dev/remit/schemas/{}/{}",
        document.id, document.version
    ));
    let properties = doc["properties"]
        .as_object_mut()
        .ok_or("missing properties")?;
    if document.id == "remit.version" {
        return Ok(());
    }
    if document.id == "remit.decision" {
        // Byte limits and canonical hex belong to Remit's private file format.
        properties["request_json"]["maxLength"] = json!(8192);
        properties["canonical"]["maxLength"] = json!(262144);
        properties["canonical"]["pattern"] = json!("^(?:[0-9a-f]{2})+$");
        for field in ["snapshot_sha256", "id"] {
            properties[field]["pattern"] = json!("^[0-9a-f]{64}$");
        }
        return Ok(());
    }
    let identity = properties
        .get_mut("_schema")
        .ok_or("missing message identity")?;
    *identity = json!({"const":{"id":document.id,"version":document.version}});
    for (key, schema) in [
        ("t", json!({"type":"integer","minimum":0})),
        ("seq", json!({"type":"integer","minimum":0})),
        ("run", json!({"type":"string","minLength":1})),
    ] {
        if properties.insert(key.to_owned(), schema).is_some() {
            return Err(format!("Writer owns {key}").into());
        }
    }
    let required = doc["required"].as_array_mut().ok_or("missing required")?;
    required.extend(["t", "seq", "run"].map(Value::from));
    Ok(())
}

fn main() -> Result<()> {
    let check = match std::env::args().nth(1).as_deref() {
        Some("generate") => false,
        Some("check") => true,
        _ => return Err("Expected generate or check".into()),
    };
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let sdl = fs::read_to_string(root.join("remit/cli/messages.graphql"))?;
    let ir = wesley_core::lower_schema_sdl(&sdl)?;
    let model = catalog(&ir)?;
    let bindings = rust::render(&model)?;
    output(&root.join("remit/cli/messages.rs"), &bindings, check)?;
    let directory = root.join("schemas");
    let mut expected = BTreeSet::new();
    for mut doc in json_schema::documents(&model) {
        wire(&mut doc)?;
        let name = doc
            .id
            .strip_prefix("remit.")
            .ok_or("Expected remit namespace")?;
        let file = directory.join(format!("{name}.json"));
        output(&file, &json_schema::print(&doc), check)?;
        expected.insert(file);
    }
    // A removed declaration leaves no document to compare. Report any
    // leftover schemas so the maintainer can review them before deletion.
    for entry in fs::read_dir(directory)? {
        let path = entry?.path();
        if path.extension().is_some_and(|ext| ext == "json") && !expected.contains(&path) {
            return Err(format!("Unexpected schema {}", path.display()).into());
        }
    }
    Ok(())
}
