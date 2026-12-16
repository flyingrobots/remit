//! Offline authority reference profile. All identifiers are fixture-local.
//! Only the embedding verifier can establish the meaning of a supplied snapshot.
//! An evaluation never issues or consumes authority.
#![forbid(unsafe_code)]
#![deny(missing_docs, clippy::print_stdout, clippy::print_stderr, clippy::exit)]
#![deny(clippy::arithmetic_side_effects)]

mod engine;
mod wire;
pub use engine::{Pending, evaluate};
use wire::Encode;
pub use wire::{DecisionReceipt, request_id, verify};

/// An opaque commitment. Local numeric names are scoped by the authenticated profile.
pub type Digest = [u8; 32];

macro_rules! record {
    ($(#[$doc:meta])* $name:ident { $($(#[$field:meta])* $key:ident:$ty:ty),* $(,)? })=>{
        $(#[$doc])* #[derive(Debug,Clone,Copy,PartialEq,Eq,PartialOrd,Ord)]
        pub struct $name { $($(#[$field])* pub $key:$ty),* }
        impl Encode for $name {fn put(&self,out:&mut Vec<u8>){$(self.$key.put(out);)*}}
    }
}
macro_rules! choices {
    ($(#[$doc:meta])* $name:ident { $($(#[$field:meta])* $key:ident=$tag:literal),* $(,)? })=>{
        $(#[$doc])* #[derive(Debug,Clone,Copy,PartialEq,Eq,PartialOrd,Ord)]
        pub enum $name { $($(#[$field])* $key),* }
        impl Encode for $name {fn put(&self,out:&mut Vec<u8>){let tag:u64=match self {$(Self::$key=>$tag),*};tag.put(out);}}
    }
}
choices! {
/// Evidence about one proposition under a single-valued law.
Truth {
/// Established.
Yes=1,
/// Refuted.
No=2,
/// Evidence insufficient.
Open=3,
/// Mutually exclusive authenticated facts.
Conflict=4
}}
choices! {
/// Requested consequence. Tags double as disjoint permission bits.
Permission{
/// Produce a candidate.
Propose=1,
/// Request admission.
Submit=2,
/// Execute an admitted transformation.
Apply=4,
/// Convey the named payload.
Delegate=8
}}
impl Permission {
    /// Bit for finite right sets.
    pub const fn bit(self) -> u64 {
        match self {
            Self::Propose => 1,
            Self::Submit => 2,
            Self::Apply => 4,
            Self::Delegate => 8,
        }
    }
}
choices! {
/// Consumer-required checkpoint.
Boundary{
/// Accept a submission.
Admission=1,
/// Assign work.
Dispatch=2,
/// Start execution.
Execution=3,
/// Commit an effect.
Commit=4,
/// Reassess visibility.
Observation=5
}}
choices! {
/// Replay repeats the original mode on its original inputs.
Mode{
/// Fresh evaluation.
New=1,
/// Exact earlier admission presented.
Retained=2,
/// Alternative policy question.
Reassess=3
}}
choices! {
/// Policy result only.
Judgment{
/// Sufficient authority established.
Authorized=1,
/// Refuted under applicable laws.
Denied=2,
/// Unresolved or exhausted.
Underdetermined=3,
/// Decisive contradiction.
Inconsistent=4
}}
choices! {
/// Failures outside the policy logic.
EvaluationError{
/// Invalid structure.
Malformed=1,
/// Host rejected the material.
InvalidWitness=2,
/// Outside the supported profile.
Unsupported=3,
/// Cannot produce a valid answer.
EvaluatorFailure=4
}}
record! {
/// Product order on two authenticated linear lanes, no universal clock.
Cut{
/// Authority lane prefix.
authority:u64,
/// Application lane prefix.
application:u64
}}
impl Cut {
    /// Both lane prefixes must be included.
    pub const fn includes(self, prior: Self) -> bool {
        self.authority >= prior.authority && self.application >= prior.application
    }
}
record! {
/// Operation scope. The host assigns finite resource bits in the pinned vocabulary.
Scope{
/// Resource set.
resources:u64,
/// Consuming application.
audience:u64,
/// Finite purpose mask, compared by inclusion.
purpose:u64,
/// Operation and package version.
package:u64,
/// Frozen graph state.
basis:u64,
/// None means direct, Some names the parent under the fixed child rule.
parent:Option<u64>,
/// Proposed coordinate.
target:u64,
/// Maximum execution charge.
budget:u64
}}
record! {
/// Additional parameters required only on a delegation request.
Payload{
/// Intended new holder.
recipient:u64,
/// Rights to convey.
rights:u64,
/// Remaining hops.
depth:u64
}}
record! {
/// Assertions only until independently bound by the host.
Request{
/// Principal performing the action.
actor:u64,
/// Root principal represented.
represented:u64,
/// Exact consequence.
permission:Permission,
/// Complete proposed scope.
scope:Scope,
/// Delegation parameters.
payload:Option<Payload>,
/// Commitment to original operation, arguments and external subject.
subject:Digest
}}
record! {
/// Root or attenuated link. Only the authenticated owner's registry may introduce roots.
Allocation{
/// Unique authority reference.
id:u64,
/// None for a root.
parent:Option<u64>,
/// Granting principal.
issuer:u64,
/// Receiving principal.
holder:u64,
/// Independently exercisable permission mask.
exercise:u64,
/// Transferable permission mask.
transfer:u64,
/// Maximum remaining hops.
depth:u64,
/// Finite validity downset.
until:Cut,
/// Allocated scope.
scope:Scope,
/// Authenticated standing apart from explicit withdrawals.
standing:Truth
}}
/// A withdrawal applies to exactly one kind of authority.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Subject {
    /// Link or root ID.
    Link(u64),
    /// Domain-wide permission.
    Capability(Permission),
    /// Domain-wide principal.
    Principal(u64),
    /// Unsupported self-reinstatement report, preserved but ineffective.
    Reinstate(u64),
}
record! {
/// Authenticated withdrawal and jurisdiction window from the policy roster.
Withdrawal{
/// Event identifier.
id:u64,
/// Principal making the report.
by:u64,
/// Target of withdrawal.
subject:Subject,
/// Resource mask for broader prohibitions.
resources:u64,
/// Issuance cut for jurisdiction.
issued:Cut,
/// Inclusive effective cut.
effective:Cut,
/// First cut without issuer jurisdiction, if known.
lost:Option<Cut>,
/// Roster coverage for this withdrawal.
jurisdiction:Truth,
/// Whether the report is effective, independent of chronology.
standing:Truth
}}
/// Individually authenticated facts, ordered by variant and fields.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Fact {
    /// Allocation or delegation.
    Right(Allocation),
    /// Negative authority record.
    Withdraw(Withdrawal),
}
record! {
/// Authenticated application observation for a Follow request.
Observation{
/// Independent preparation basis.
basis:u64,
/// Observed parent.
parent:u64,
/// Observed unique child.
child:u64,
/// Completeness of the single-child observation.
complete:Truth,
/// Authentication evidence reference.
proof:Digest
}}
record! {
/// Independently selected authority policy.
Policy{
/// Immutable rule identity and roster commitment.
law:Digest,
/// Policy epoch.
epoch:u64,
/// Domain owner.
owner:u64,
/// Explicit forbidden permissions.
forbidden:u64,
/// Retain a matching admission for later lifecycle steps.
retain:bool,
/// Policy fuel limit.
fuel:u64
}}
record! {
/// Authenticated historical admission context. No grant can be constructed from it.
Admission{
/// Exact admitted request.
request:Digest,
/// Original policy.
policy:Policy,
/// Earlier frontier.
cut:Cut,
/// Prior decision.
decision:Digest,
/// Independent authority for the retained step.
valid:Truth,
/// Specific permitted continuation.
boundary:Boundary
}}
record! {
/// Host-authenticated obligations and policy inputs for this exact request.
Context{
/// Exact invocation subject.
request:Request,
/// Selected rules.
policy:Policy,
/// Authenticated joint frontier.
cut:Cut,
/// Original or counterfactual question.
mode:Mode,
/// Requested consequence point.
boundary:Boundary,
/// Verification profile, anchors and admitted aperture.
profile:Digest,
/// Closure over potentially sufficient routes.
closed:bool,
/// No undisclosed global bar, including applicable revocation coverage.
clearance:Truth,
/// Current coverage of the selected cut.
fresh:Truth,
/// Matching application submission, required for Apply.
submission:Truth,
/// Verified graph observation when supplied.
observation:Option<Observation>,
/// Prior admission if retained authority is claimed.
admission:Option<Admission>,
/// Requested semantic fuel.
fuel:u64,
/// Receipt size ceiling.
output:u64,
/// Edge charge version, one or two.
accounting:u64
}}
/// Raw authenticated materials from a host adapter. These alone cannot be evaluated.
pub struct Materials {
    /// The adapter must bind every field to its independent context.
    pub context: Context,
    /// The adapter must apply the delivery cap before allocating.
    pub facts: Vec<Fact>,
}
/// Installed by the embedding owner. Implementations own authentication, ancestry,
/// issuer roster, policy selection, coverage and binding. Never accept a trust flag.
pub trait Verifier {
    /// Authenticate an immutable bundle against independently configured anchors.
    /// # Errors
    /// Reject invalid, unsupported or oversized witnesses.
    fn authenticate(&self, bundle: &[u8]) -> Result<Materials, EvaluationError>;
}
/// Opaque normalized snapshot. Host adapters are part of the trust boundary.
pub struct EvaluationV1 {
    context: Context,
    facts: Vec<Fact>,
}
impl EvaluationV1 {
    /// Authenticate and normalize a bundle through the owner's trusted port.
    /// # Errors
    /// Reject host failures, ambiguous records and unsupported limits.
    pub fn load(host: &impl Verifier, bundle: &[u8]) -> Result<Self, EvaluationError> {
        if bundle.len() > 65536 {
            return Err(EvaluationError::Unsupported);
        }
        let Materials {
            mut context,
            mut facts,
        } = host.authenticate(bundle)?;
        if facts.len() > 256 || !matches!(context.accounting, 1 | 2) {
            return Err(EvaluationError::Unsupported);
        }
        context.fuel = context.fuel.min(context.policy.fuel).min(4096);
        context.output = context.output.min(131_072);
        facts.sort_unstable();
        facts.dedup();
        engine::validate(&context, &facts)?;
        let snapshot = Self { context, facts };
        if snapshot.bytes().len() > 65536 {
            return Err(EvaluationError::Unsupported);
        }
        Ok(snapshot)
    }
}

/// Preconfigured host projection for the specific recipient and purpose.
pub trait Disclosure {
    /// Must be independently established by host policy, never by the requester.
    fn projection(&self) -> Projection;
}
/// Authorized information boundary.
pub enum Projection {
    /// Hide even event existence.
    Restricted,
    /// Reveal the verdict alone.
    Verdict,
    /// Reveal occurrence only.
    Occurrence,
}
/// Return only the permitted bytes. Missing and failed evaluations use None.
/// Traffic, timing and privileged receipt access remain the host's responsibility.
pub fn explain(receipt: Option<&DecisionReceipt>, host: &impl Disclosure) -> &'static [u8] {
    match (host.projection(), receipt) {
        (Projection::Occurrence, Some(_)) => b"Reported",
        (Projection::Verdict, Some(r)) => match r.judgment() {
            Judgment::Authorized => b"Authorized",
            Judgment::Denied => b"Denied",
            Judgment::Underdetermined => b"Underdetermined",
            Judgment::Inconsistent => b"Inconsistent",
        },
        _ => b"WITHHELD",
    }
}
