//! Offline decision replay.
#![forbid(unsafe_code)]

pub use reference::{DecisionReceipt, Judgment};

#[derive(Debug)]
pub struct Pinned;
pub struct Decision(DecisionReceipt);

#[derive(Debug, PartialEq, Eq)]
pub enum Error {
    InvalidTrust,
    InputMismatch,
    InvalidRequest,
    InvalidSnapshot,
    Oversized,
    ReceiptMismatch,
    InvalidReceipt,
    Evaluation(reference::EvaluationError),
}

impl Pinned {
    pub fn load(_: &[u8]) -> Result<Self, Error> {
        Err(Error::Evaluation(reference::EvaluationError::Unsupported))
    }
    pub fn evaluate(&self, _: &[u8], _: &[u8]) -> Result<Decision, Error> {
        Err(Error::Evaluation(reference::EvaluationError::Unsupported))
    }
    pub fn verify(&self, _: &[u8], _: &[u8]) -> Result<Decision, Error> {
        Err(Error::Evaluation(reference::EvaluationError::Unsupported))
    }
    pub fn explain(&self, _: &[u8], _: &[u8]) -> &'static str {
        "WITHHELD"
    }
}
impl Decision {
    pub fn receipt(&self) -> &DecisionReceipt {
        &self.0
    }
    pub fn to_json(&self) -> Result<Vec<u8>, Error> {
        Err(Error::InvalidReceipt)
    }
}
