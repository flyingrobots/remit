use crate::Pending;
use crate::{
    Context, Digest, EvaluationError, EvaluationV1, Fact, Judgment, Request, Subject, Truth,
    engine::Trace, evaluate,
};
use sha2::{Digest as _, Sha256};

pub(super) trait Encode {
    fn put(&self, out: &mut Vec<u8>);
    fn bytes(&self) -> Vec<u8> {
        let mut out = Vec::new();
        self.put(&mut out);
        out
    }
}
impl Encode for u64 {
    fn put(&self, out: &mut Vec<u8>) {
        out.extend(self.to_be_bytes());
    }
}
impl Encode for bool {
    fn put(&self, out: &mut Vec<u8>) {
        u64::from(*self).put(out);
    }
}
impl Encode for Digest {
    fn put(&self, out: &mut Vec<u8>) {
        out.extend(self);
    }
}
impl<T: Encode> Encode for Option<T> {
    fn put(&self, out: &mut Vec<u8>) {
        self.is_some().put(out);
        if let Some(value) = self {
            value.put(out);
        }
    }
}
fn size<T>(v: &[T]) -> u64 {
    u64::try_from(v.len()).unwrap_or(u64::MAX)
}
impl<T: Encode> Encode for Vec<T> {
    fn put(&self, out: &mut Vec<u8>) {
        size(self).put(out);
        for item in self {
            item.put(out);
        }
    }
}
impl Encode for (u64, Truth) {
    fn put(&self, out: &mut Vec<u8>) {
        self.0.put(out);
        self.1.put(out);
    }
}
impl Encode for Pending {
    fn put(&self, out: &mut Vec<u8>) {
        match self {
            Self::Index(n) => {
                1_u64.put(out);
                n.put(out);
            }
            Self::Visit(id) => {
                2_u64.put(out);
                id.put(out);
            }
            Self::Resolve => 3_u64.put(out),
            Self::Output => 4_u64.put(out),
        }
    }
}
impl Encode for Subject {
    fn put(&self, out: &mut Vec<u8>) {
        match self {
            Self::Link(id) => {
                1_u64.put(out);
                id.put(out);
            }
            Self::Capability(p) => {
                2_u64.put(out);
                p.put(out);
            }
            Self::Principal(id) => {
                3_u64.put(out);
                id.put(out);
            }
            Self::Reinstate(id) => {
                4_u64.put(out);
                id.put(out);
            }
        }
    }
}
impl Encode for Fact {
    fn put(&self, out: &mut Vec<u8>) {
        match self {
            Self::Right(a) => {
                1_u64.put(out);
                a.put(out);
            }
            Self::Withdraw(w) => {
                2_u64.put(out);
                w.put(out);
            }
        }
    }
}
impl Encode for EvaluationV1 {
    fn put(&self, out: &mut Vec<u8>) {
        self.context.put(out);
        self.facts.put(out);
    }
}
fn frame(label: &[u8], body: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    size(label).put(&mut out);
    out.extend(label);
    size(body).put(&mut out);
    out.extend(body);
    out
}
/// Grant-independent request commitment. No signature or permission is implied.
pub fn request_id(req: &Request) -> Digest {
    Sha256::digest(frame(b"authority/v1/R", &req.bytes())).into()
}

/// Internal derivation. All accessors are for authorized internal use only.
pub struct DecisionReceipt {
    bytes: Vec<u8>,
    identity: Digest,
    judgment: Judgment,
    trace: Trace,
    context: Context,
    support: Vec<Fact>,
}
impl DecisionReceipt {
    pub(super) fn finish(
        input: &EvaluationV1,
        mut judgment: Judgment,
        mut trace: Trace,
    ) -> Result<Self, EvaluationError> {
        let context = input.context;
        let mut body = Vec::new();
        request_id(&context.request).put(&mut body);
        input.put(&mut body);
        judgment.put(&mut body);
        trace.indexed.put(&mut body);
        trace.spent.put(&mut body);
        trace.depth.put(&mut body);
        trace.sufficient.put(&mut body);
        trace.pending.put(&mut body);
        trace.global.put(&mut body);
        trace.visits.put(&mut body);
        trace.support.put(&mut body);
        let mut bytes = frame(b"authority/v1/D", &body);
        if size(&bytes) > context.output {
            // Bind the withheld diagnostic transcript, including any earlier exhaustion.
            let full: Digest = Sha256::digest(&bytes).into();
            judgment = Judgment::Underdetermined;
            trace.pending = Some(Pending::Output);
            let mut compact = Vec::new();
            request_id(&context.request).put(&mut compact);
            full.put(&mut compact);
            judgment.put(&mut compact);
            trace.spent.put(&mut compact);
            trace.sufficient.put(&mut compact);
            trace.pending.put(&mut compact);
            bytes = frame(b"authority/v1/D/exhausted", &compact);
            if size(&bytes) > context.output {
                return Err(EvaluationError::EvaluatorFailure);
            }
        }
        let identity = Sha256::digest(&bytes).into();
        let support = input
            .facts
            .iter()
            .copied()
            .filter(|f| match f {
                Fact::Right(a) => trace.support.contains(&a.id),
                Fact::Withdraw(w) => match w.subject {
                    Subject::Link(id) => trace.support.contains(&id),
                    _ => w.bars(&context),
                },
            })
            .collect();
        Ok(Self {
            bytes,
            identity,
            judgment,
            trace,
            context,
            support,
        })
    }
    /// Canonical D preimage, including private facts.
    pub fn canonical(&self) -> &[u8] {
        &self.bytes
    }
    /// SHA-256 of canonical bytes.
    pub fn identity(&self) -> Digest {
        self.identity
    }
    /// Semantic result, without any grant.
    pub fn judgment(&self) -> Judgment {
        self.judgment
    }
    /// First blocked operation, or output if the full transcript itself did not fit.
    pub fn pending(&self) -> Option<Pending> {
        self.trace.pending
    }
    /// Combined non-path obligations after indexing, or the retained decision status.
    pub fn global(&self) -> Option<Truth> {
        self.trace.global
    }
    /// Number of unique facts indexed before traversal.
    pub fn indexed(&self) -> u64 {
        self.trace.indexed
    }
    /// Deepest visited path in edges.
    pub fn depth(&self) -> u64 {
        self.trace.depth
    }
    /// Semantic units consumed.
    pub fn spent(&self) -> u64 {
        self.trace.spent
    }
    /// Baseline diagnostic traversal or final resolution stopped early.
    pub fn exhausted(&self) -> bool {
        self.trace.pending.is_some()
    }
    /// A sufficient derivation existed before diagnostics ended.
    pub fn sufficient(&self) -> bool {
        self.trace.sufficient
    }
    /// Ordered first sufficient path, excluding global requirements.
    pub fn path(&self) -> &[u64] {
        &self.trace.support
    }
    /// Visited allocation and whether the path ending there sufficed locally.
    pub fn visits(&self) -> &[(u64, Truth)] {
        &self.trace.visits
    }
    /// Compare positive path support within one context. Never equate absent paths.
    pub fn same_support(&self, other: &Self) -> bool {
        self.judgment == Judgment::Authorized
            && other.judgment == Judgment::Authorized
            && !self.trace.support.is_empty()
            && self.context == other.context
            && self.support == other.support
    }
}
/// Replay against freshly authenticated input. Untrusted bytes never construct a receipt.
/// # Errors
/// Propagates evaluation failures.
pub fn verify(input: &EvaluationV1, bytes: &[u8]) -> Result<bool, EvaluationError> {
    Ok(evaluate(input)?.canonical() == bytes)
}
