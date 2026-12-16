//! Evaluate and replay an authority decision offline.
//!
//! `Pinned` checks exact bytes against inputs the operator already trusts.
//! For other acquisition and authentication policies, use [`host`].
//! Neither API grants authority or performs the requested action.
//!
//! ```
//! use remit::{Judgment, Pinned};
//! let request = include_bytes!("../examples/offline/request.json");
//! let snapshot = include_bytes!("../examples/offline/evidence/snapshot.json");
//! let trust = include_bytes!("../examples/offline/trust.json");
//! let decision = Pinned::load(trust)?.evaluate(request, snapshot)?;
//! let saved = decision.to_json()?;
//! let observer = Pinned::load(trust)?;
//! let replay = observer.verify(&saved, snapshot)?;
//! assert_eq!(replay.receipt().judgment(), Judgment::Authorized);
//! assert_eq!(observer.explain(&saved, snapshot), "Authorized");
//! # Ok::<(), remit::Error>(())
//! ```
#![forbid(unsafe_code)]
#![deny(missing_docs, clippy::arithmetic_side_effects)]

extern crate alloc;

/// Generated transport types. Reconstruct a decision with [`Pinned::verify`] before trusting a claim.
#[rustfmt::skip]
#[allow(missing_docs,reason="Generated message bindings carry the SDL documentation")]
#[path = "../cli/messages.rs"]
pub mod messages;

mod input;
mod record;
mod trust;

pub use record::Decision;
pub use reference::{DecisionReceipt, Judgment};
pub use trust::Pinned;

/// The original v1 port for hosts that authenticate their own evidence.
///
/// Implement [`host::Verifier`] with independent policy, jurisdiction, coverage and
/// historical inputs. Use [`host::EvaluationV1::load`] before [`host::evaluate`] or [`host::verify`].
/// Call [`host::explain`] with the host's projection before returning any information
/// to a recipient. Privileged receipts can contain private facts.
pub mod host {
    pub use reference::{
        Admission, Allocation, Boundary, Context, Cut, DecisionReceipt, Digest, Disclosure,
        EvaluationError, EvaluationV1, Fact, Judgment, Materials, Mode, Observation, Payload,
        Pending, Permission, Policy, Projection, Request, Scope, Subject, Truth, Verifier,
        Withdrawal, evaluate, explain, request_id, verify,
    };
}

/// Maximum byte lengths, inclusive, before parsing or hashing any file.
pub mod limits {
    /// Operator configuration.
    pub const TRUST: usize = 4096;
    /// Original request, also checked when carried by a receipt.
    pub const REQUEST: usize = 8192;
    /// Original snapshot under the v1 delivery bound.
    pub const SNAPSHOT: usize = 65536;
    /// Hex-encoded v1 bytes plus the escaped request and a small header.
    pub const RECEIPT: usize = 327_680;
}

/// Failure to establish or replay an input. No variant is a policy judgment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    /// The operator must provide a supported trust document.
    InvalidTrust,
    /// One of the input files differs from the independently selected bytes.
    InputMismatch,
    /// The pinned request has an invalid shape or version.
    InvalidRequest,
    /// The pinned snapshot has an invalid shape or version.
    InvalidSnapshot,
    /// At least one file exceeds its [`limits`] bound.
    Oversized,
    /// The claimed record differs from the reconstructed decision.
    ReceiptMismatch,
    /// The receipt envelope could not be read or encoded.
    InvalidReceipt,
    /// The original v1 evaluator rejected the material or could not complete.
    Evaluation(host::EvaluationError),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::InvalidTrust => {
                "expected a remit.trust.v1 file with both digests and a projection"
            }
            Self::InputMismatch => "request or snapshot differs from the trusted bytes",
            Self::InvalidRequest => "expected a valid remit.request.v1 document",
            Self::InvalidSnapshot => {
                "expected a valid remit.snapshot.v1 document with at most 256 facts"
            }
            Self::Oversized => "input exceeds the offline profile byte limit",
            Self::ReceiptMismatch => "receipt differs from the reconstructed decision",
            Self::InvalidReceipt => "invalid remit.decision envelope",
            Self::Evaluation(e) => return write!(f, "v1 evaluation failed ({e:?})"),
        })
    }
}
impl std::error::Error for Error {}
