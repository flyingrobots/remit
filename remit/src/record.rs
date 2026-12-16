//! This module owns the private JSON envelope around the existing canonical bytes.
use crate::{DecisionReceipt, Error, Judgment};
use serde::{Deserialize, Serialize};

#[derive(Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct Schema {
    id: String,
    version: String,
}

#[derive(Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(super) struct Envelope {
    #[serde(rename = "_schema")]
    schema: Schema,
    event: String,
    pub request_json: String,
    snapshot_sha256: String,
    judgment: String,
    id: String,
    canonical: String,
}

/// A privileged in-memory result. It can only be obtained by running the
/// evaluator. Its serialized form may contain private inputs and trace data.
pub struct Decision {
    request: String,
    snapshot_digest: crate::host::Digest,
    receipt: DecisionReceipt,
}

impl Decision {
    pub(super) fn new(
        request: &str,
        receipt: DecisionReceipt,
        snapshot_digest: crate::host::Digest,
    ) -> Self {
        Self {
            request: request.to_owned(),
            snapshot_digest,
            receipt,
        }
    }

    /// Borrow the original reference receipt. For trusted callers only.
    #[must_use]
    pub fn receipt(&self) -> &DecisionReceipt {
        &self.receipt
    }

    /// Encode one compact, private JSON object without a trailing newline.
    /// The original request, canonical bytes and identity are included for replay.
    ///
    /// # Errors
    /// Returns [`Error::InvalidReceipt`] if encoding fails.
    pub fn to_json(&self) -> Result<Vec<u8>, Error> {
        serde_json::to_vec(&self.envelope()).map_err(|_| Error::InvalidReceipt)
    }

    pub(super) fn check(&self, claim: &Envelope) -> Result<(), Error> {
        if &self.envelope() != claim {
            return Err(Error::ReceiptMismatch);
        }
        Ok(())
    }

    fn envelope(&self) -> Envelope {
        let judgment = match self.receipt.judgment() {
            Judgment::Authorized => "Authorized",
            Judgment::Denied => "Denied",
            Judgment::Underdetermined => "Underdetermined",
            Judgment::Inconsistent => "Inconsistent",
        };
        Envelope {
            schema: Schema {
                id: "remit.decision".to_owned(),
                version: "1.0.0".to_owned(),
            },
            event: "decision".to_owned(),
            request_json: self.request.clone(),
            snapshot_sha256: hex(&self.snapshot_digest),
            judgment: judgment.to_owned(),
            id: hex(&self.receipt.identity()),
            canonical: hex(self.receipt.canonical()),
        }
    }
}

fn hex(bytes: &[u8]) -> String {
    let mut text = String::with_capacity(bytes.len().saturating_mul(2));
    for byte in bytes {
        use std::fmt::Write as _;
        // Formatting a byte into a String has no I/O failure path.
        let _ = write!(text, "{byte:02x}");
    }
    text
}
