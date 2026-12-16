//! Preserve native paths through Wesley's string parser and Parley-vous history.
use std::{
    collections::BTreeMap,
    ffi::{OsStr, OsString},
    fmt::Write,
    os::unix::ffi::OsStrExt,
    path::{Path, PathBuf},
};

#[derive(Default)]
pub(crate) struct Invocation {
    pub tokens: Vec<String>,
    paths: BTreeMap<String, PathBuf>,
}

impl Invocation {
    pub(crate) fn new(args: impl Iterator<Item = OsString>) -> Self {
        let mut invocation = Self::default();
        let mut options = true;
        for arg in args {
            let token = if options && arg.as_bytes().starts_with(b"--") {
                if arg == "--" {
                    options = false;
                }
                // Escape a joined value exactly as we would a separate operand.
                if let Some(at) = arg.as_bytes().iter().position(|b| *b == b'=') {
                    let (flag, value) = arg.as_bytes().split_at(at);
                    let flag = invocation.encode(OsStr::from_bytes(flag));
                    let operand = OsStr::from_bytes(value.strip_prefix(b"=").unwrap_or(value));
                    format!("{flag}={}", invocation.encode(operand))
                } else {
                    invocation.encode(&arg)
                }
            } else {
                invocation.encode(&arg)
            };
            invocation.tokens.push(token);
        }
        invocation
    }

    fn encode(&mut self, arg: &OsStr) -> String {
        const PREFIX: &str = "remit:os:";
        if let Some(text) = arg.to_str()
            && !text.starts_with(PREFIX)
            && !text.starts_with("-remit:os:")
        {
            return text.to_owned();
        }
        // Escape reserved names too. An invalid flag must stay an invalid flag.
        let mut key = String::from(PREFIX);
        if arg.as_bytes().starts_with(b"-") {
            key.insert(0, '-');
        }
        for byte in arg.as_bytes() {
            let _ = write!(key, "{byte:02x}");
        }
        self.paths.insert(key.clone(), PathBuf::from(arg));
        key
    }

    pub(crate) fn path<'a>(&'a self, arg: &'a str) -> &'a Path {
        self.paths
            .get(arg)
            .map_or_else(|| Path::new(arg), PathBuf::as_path)
    }
}
