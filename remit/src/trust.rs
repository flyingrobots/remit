//! This module owns exact-byte trust and the host's disclosure decision.
use crate::{Decision, Error, host, input, limits};
use serde::Deserialize;
use sha2::{Digest, Sha256};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Trust {
    format: String,
    #[serde(deserialize_with = "input::digest")]
    request_sha256: host::Digest,
    #[serde(deserialize_with = "input::digest")]
    snapshot_sha256: host::Digest,
    projection: Access,
}

#[derive(Deserialize)]
#[serde(try_from = "String")]
enum Access {
    Restricted,
    Occurrence,
    Verdict,
}

/// A local operator's independently obtained commitments and disclosure policy.
///
/// A digest establishes byte equality. The operator must decide beforehand
/// whether the sources, their jurisdiction and their coverage are sufficient.
/// Never accept configuration supplied by the party submitting a request.
///
/// The projection belongs to this exact delivery. A pinned configuration
/// cannot authorize a projection for an unrelated receipt.
///
/// ```compile_fail,E0277
/// fn mixed(host: &remit::Pinned, elsewhere: &remit::DecisionReceipt) {
///     let _ = remit::host::explain(Some(elsewhere), host);
/// }
/// ```
pub struct Pinned(Trust);

impl Pinned {
    /// Load a bounded `remit.trust.v1` document from a trusted channel.
    /// This and all replay operations allocate in memory and perform no I/O.
    ///
    /// # Errors
    /// Rejects oversize, missing, ambiguous or unsupported configuration.
    pub fn load(trust: &[u8]) -> Result<Self, Error> {
        bound(trust, limits::TRUST)?;
        let pins: Trust = input::object(trust).ok_or(Error::InvalidTrust)?;
        if pins.format != "remit.trust.v1" {
            return Err(Error::InvalidTrust);
        }
        Ok(Self(pins))
    }

    /// Check the original inputs and evaluate the exact request at its pinned cut.
    /// Returns a privileged record even for a denial or an open answer.
    ///
    /// # Errors
    /// Rejects oversized, changed, unsupported or malformed inputs, and propagates
    /// v1 failures separately from the four judgments.
    pub fn evaluate(&self, request: &[u8], snapshot: &[u8]) -> Result<Decision, Error> {
        bound(request, limits::REQUEST)?;
        bound(snapshot, limits::SNAPSHOT)?;
        if host::Digest::from(Sha256::digest(request)) != self.0.request_sha256
            || host::Digest::from(Sha256::digest(snapshot)) != self.0.snapshot_sha256
        {
            return Err(Error::InputMismatch);
        }
        let q: input::Question = input::object(request).ok_or(Error::InvalidRequest)?;
        if q.format != "remit.request.v1" {
            return Err(Error::InvalidRequest);
        }
        let text = str::from_utf8(request).map_err(|_| Error::InvalidRequest)?;
        let input =
            host::EvaluationV1::load(&Selected(q.request), snapshot).map_err(|e| match e {
                host::EvaluationError::InvalidWitness => Error::InvalidSnapshot,
                other => Error::Evaluation(other),
            })?;
        let receipt = host::evaluate(&input).map_err(Error::Evaluation)?;
        Ok(Decision::new(text, receipt, self.0.snapshot_sha256))
    }

    /// Reconstruct a privileged record and check every claimed field. The original
    /// request is carried inside the envelope and must match its independent pin.
    ///
    /// # Errors
    /// In addition to [`Self::evaluate`] failures, rejects a malformed envelope
    /// or a claim that differs from the replay, including the receipt bytes.
    pub fn verify(&self, record: &[u8], snapshot: &[u8]) -> Result<Decision, Error> {
        bound(record, limits::RECEIPT)?;
        let claim: crate::record::Envelope = input::object(record).ok_or(Error::InvalidReceipt)?;
        let actual = self.evaluate(claim.request_json.as_bytes(), snapshot)?;
        actual.check(&claim)?;
        Ok(actual)
    }

    /// Return only the host-approved projection of a freshly verified decision.
    /// Restricted, missing and invalid inputs share the same withheld result.
    /// This controls the returned value, not timing or access to the input files.
    #[must_use]
    pub fn explain(&self, record: &[u8], snapshot: &[u8]) -> &'static str {
        if matches!(self.0.projection, Access::Restricted) {
            return "WITHHELD";
        }
        let decision = self.verify(record, snapshot).ok();
        let bytes = host::explain(decision.as_ref().map(Decision::receipt), &self.0.projection);
        str::from_utf8(bytes).unwrap_or("WITHHELD")
    }
}

impl host::Disclosure for Access {
    fn projection(&self) -> host::Projection {
        match self {
            Access::Restricted => host::Projection::Restricted,
            Access::Occurrence => host::Projection::Occurrence,
            Access::Verdict => host::Projection::Verdict,
        }
    }
}

fn bound(bytes: &[u8], limit: usize) -> Result<(), Error> {
    if bytes.len() > limit {
        return Err(Error::Oversized);
    }
    Ok(())
}

// Private and short-lived. Only the pin check above can introduce this request.
// The immutable borrow passed to load is the very slice that was hashed.
struct Selected(host::Request);
impl host::Verifier for Selected {
    fn authenticate(&self, bytes: &[u8]) -> Result<host::Materials, host::EvaluationError> {
        let snapshot: input::Snapshot =
            input::snapshot(bytes).ok_or(host::EvaluationError::InvalidWitness)?;
        if snapshot.format != "remit.snapshot.v1" {
            return Err(host::EvaluationError::InvalidWitness);
        }
        Ok(snapshot.bind(self.0))
    }
}

impl TryFrom<String> for Access {
    type Error = &'static str;
    fn try_from(name: String) -> Result<Self, Self::Error> {
        match name.as_str() {
            "Restricted" => Ok(Self::Restricted),
            "Occurrence" => Ok(Self::Occurrence),
            "Verdict" => Ok(Self::Verdict),
            _ => Err("unknown projection"),
        }
    }
}
