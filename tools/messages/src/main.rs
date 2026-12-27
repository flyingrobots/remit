//! Generate Remit's typed messages and the schemas used by the native writer.
#![forbid(unsafe_code)]

use serde_json::{Value, json};
use std::{collections::BTreeSet, error::Error, fs, io::ErrorKind, path::Path, process::ExitCode};
use wesley_parley_vous::{catalog, json_schema, rust};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

const REGENERATE: &str = "Regenerate from the repository root with\n\
    cargo run --locked --manifest-path tools/messages/Cargo.toml -- generate";

const EXPLICIT_REGENERATE: &str = "From the repository root, replace DIRECTORY with the absolute path of the inspected directory.\n\
    cargo run --locked --manifest-path tools/messages/Cargo.toml -- --root DIRECTORY generate";

fn output(root: &Path, file: &Path, contents: &str, check: bool, remedy: &str) -> Result<()> {
    let path = root.join(file);
    let name = file.display();
    if !check {
        fs::write(path, contents).map_err(|error| format!("Cannot write {name}: {error}"))?;
        return Ok(());
    }
    match fs::read_to_string(path) {
        Ok(actual) if actual == contents => Ok(()),
        Ok(_) => Err(format!("Stale generated file: {name}\n\n{remedy}").into()),
        Err(error) if error.kind() == ErrorKind::NotFound => {
            Err(format!("Missing generated file: {name}\n\n{remedy}").into())
        }
        Err(error) => Err(format!("Cannot read {name}: {error}").into()),
    }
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

fn run() -> Result<()> {
    const USAGE: &str = "Usage: remit-messages [--root DIRECTORY] check|generate";
    let mut args = std::env::args_os().skip(1).peekable();
    let (root, remedy) = if args.peek().is_some_and(|arg| arg == "--root") {
        args.next();
        (
            std::path::PathBuf::from(args.next().filter(|p| !p.is_empty()).ok_or(USAGE)?),
            EXPLICIT_REGENERATE,
        )
    } else {
        (
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."),
            REGENERATE,
        )
    };
    let mode = args.next().ok_or(USAGE)?;
    let check = match (mode.to_str(), args.next()) {
        (Some("check"), None) => true,
        (Some("generate"), None) => false,
        _ => return Err(USAGE.into()),
    };
    let declaration = "remit/cli/messages.graphql";
    let sdl = fs::read_to_string(root.join(declaration))
        .map_err(|error| format!("Cannot read {declaration}: {error}"))?;
    let ir = wesley_core::lower_schema_sdl(&sdl)?;
    let model = catalog(&ir)?;
    let bindings = rust::render(&model)?;
    output(
        &root,
        Path::new("remit/cli/messages.rs"),
        &bindings,
        check,
        remedy,
    )?;
    let directory = Path::new("schemas");
    if !check {
        fs::create_dir_all(root.join(directory))
            .map_err(|error| format!("Cannot create {}: {error}", directory.display()))?;
    }
    let mut expected = BTreeSet::new();
    for mut doc in json_schema::documents(&model) {
        wire(&mut doc)?;
        let name = doc
            .id
            .strip_prefix("remit.")
            .ok_or("Expected remit namespace")?;
        let file = directory.join(format!("{name}.json"));
        output(&root, &file, &json_schema::print(&doc), check, remedy)?;
        expected.insert(file);
    }
    // A removed declaration leaves no document to compare. Report any
    // leftover schemas so the maintainer can review them before deletion.
    let list_error = |error| format!("Cannot list {}: {error}", directory.display());
    for entry in fs::read_dir(root.join(directory)).map_err(list_error)? {
        let path = directory.join(entry.map_err(list_error)?.file_name());
        if path.extension().is_some_and(|ext| ext == "json") && !expected.contains(&path) {
            return Err(format!("Unexpected schema: {}", path.display()).into());
        }
    }
    Ok(())
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
