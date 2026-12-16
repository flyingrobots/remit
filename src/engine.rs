use crate::{
    Admission, Allocation, Boundary, Context, Cut, DecisionReceipt, EvaluationError, EvaluationV1,
    Fact, Judgment, Mode, Permission, Request, Scope, Subject, Truth, Withdrawal, request_id,
};
use std::collections::{BTreeMap, BTreeSet};

impl Truth {
    fn and(self, other: Self) -> Self {
        use Truth::{Conflict, No, Open, Yes};
        match (self, other) {
            (No, _) | (_, No) => No,
            (Conflict, _) | (_, Conflict) => Conflict,
            (Open, _) | (_, Open) => Open,
            _ => Yes,
        }
    }
    fn invert(self) -> Self {
        match self {
            Self::No => Self::Yes,
            Self::Yes => Self::No,
            _ => self,
        }
    }
    fn or(self, other: Self) -> Self {
        self.invert().and(other.invert()).invert()
    }
    fn check(value: bool) -> Self {
        if value { Self::Yes } else { Self::No }
    }
    fn verdict(self) -> Judgment {
        match self {
            Self::Yes => Judgment::Authorized,
            Self::No => Judgment::Denied,
            Self::Conflict => Judgment::Inconsistent,
            Self::Open => Judgment::Underdetermined,
        }
    }
}

pub(super) fn validate(ctx: &Context, facts: &[Fact]) -> Result<(), EvaluationError> {
    let req = ctx.request;
    if (req.permission == Permission::Delegate) != req.payload.is_some()
        || req
            .payload
            .is_some_and(|p| p.rights == 0 || p.rights > 15 || p.depth > 16)
        || req.scope.resources == 0
        || req.scope.purpose == 0
        || ctx.policy.forbidden > 15
    {
        return Err(EvaluationError::Malformed);
    }
    let mut ids = BTreeSet::new();
    let mut links = 0_u64;
    for fact in facts {
        let id = match fact {
            Fact::Right(a) => {
                if a.depth > 16
                    || a.exercise > 15
                    || a.transfer > 15
                    || a.scope.resources == 0
                    || a.scope.purpose == 0
                    || (a.parent.is_none() && a.issuer != ctx.policy.owner)
                {
                    return Err(EvaluationError::Malformed);
                }
                if a.parent.is_some() {
                    links = links.checked_add(1).ok_or(EvaluationError::Unsupported)?;
                }
                a.id
            }
            Fact::Withdraw(w) => {
                if !w.effective.includes(w.issued) {
                    return Err(EvaluationError::Malformed);
                }
                w.id
            }
        };
        if !ids.insert(id) {
            return Err(EvaluationError::Malformed);
        }
    }
    if links > 64 {
        return Err(EvaluationError::Unsupported);
    }
    Ok(())
}
impl Scope {
    fn contains(self, child: Self) -> bool {
        child.resources & !self.resources == 0
            && child.purpose & !self.purpose == 0
            && child.budget <= self.budget
            && Self {
                resources: child.resources,
                purpose: child.purpose,
                budget: child.budget,
                ..self
            } == child
    }
}

impl Allocation {
    fn extends(&self, parent: &Self) -> bool {
        parent.holder == self.issuer
            && parent.exercise & Permission::Delegate.bit() != 0
            && (self.exercise | self.transfer) & !parent.transfer == 0
            && self.depth < parent.depth
            && parent.until.includes(self.until)
            && parent.scope.contains(self.scope)
    }
    fn permits(&self, req: &Request, path: &[u64]) -> bool {
        self.holder == req.actor
            && self.exercise & req.permission.bit() != 0
            && self.scope.contains(req.scope)
            && req.payload.is_none_or(|p| {
                self.transfer & p.rights == p.rights
                    && self.depth > p.depth
                    && !path.contains(&p.recipient)
            })
    }
}

fn at(now: Cut, event: Cut) -> Truth {
    if now.includes(event) {
        Truth::Yes
    } else if event.includes(now) {
        Truth::No
    } else {
        Truth::Open
    }
}
impl Withdrawal {
    fn active(&self, ctx: &Context, issuer: Option<u64>) -> Truth {
        let competent = self.by == ctx.policy.owner || issuer == Some(self.by);
        let office = self
            .lost
            .map_or(Truth::Yes, |loss| at(self.issued, loss).invert());
        Truth::check(competent)
            .and(office)
            .and(self.jurisdiction)
            .and(at(ctx.cut, self.effective))
            .and(self.standing)
    }
    pub(super) fn bars(&self, ctx: &Context) -> bool {
        let req = ctx.request;
        self.resources & req.scope.resources != 0
            && match self.subject {
                Subject::Principal(p) => p == req.actor || p == req.represented,
                Subject::Capability(p) => {
                    p == req.permission || req.payload.is_some_and(|d| d.rights & p.bit() != 0)
                }
                _ => false,
            }
    }
}

fn relationship(ctx: &Context) -> Truth {
    let scope = ctx.request.scope;
    let Some(parent) = scope.parent else {
        return Truth::Yes;
    };
    let Some(obs) = ctx
        .observation
        .filter(|o| o.parent == parent && o.basis == scope.basis)
    else {
        return Truth::Open;
    };
    match obs.complete {
        Truth::Yes => Truth::check(obs.child == scope.target),
        Truth::Conflict => Truth::Conflict,
        _ => Truth::Open,
    }
}

fn retention(ctx: &Context) -> Option<Truth> {
    if ctx.mode != Mode::Retained
        || !ctx.policy.retain
        || matches!(ctx.boundary, Boundary::Admission | Boundary::Observation)
    {
        return None;
    }
    match ctx.admission {
        None => Some(Truth::Open),
        Some(Admission {
            request,
            policy,
            cut,
            boundary,
            valid,
            ..
        }) if request == request_id(&ctx.request)
            && policy == ctx.policy
            && ctx.cut.includes(cut)
            && boundary == ctx.boundary =>
        {
            Some(valid)
        }
        _ => None,
    }
}

struct Index<'a> {
    children: BTreeMap<Option<u64>, Vec<&'a Allocation>>,
    withdrawals: BTreeMap<u64, Vec<&'a Withdrawal>>,
    global: Truth,
}
impl<'a> Index<'a> {
    fn new(ctx: &Context) -> Self {
        let mask = ctx.request.permission.bit() | ctx.request.payload.map_or(0, |p| p.rights);
        let submission = if ctx.request.permission == Permission::Apply {
            ctx.submission
        } else {
            Truth::Yes
        };
        let global = Truth::check(ctx.policy.forbidden & mask == 0)
            .and(ctx.clearance)
            .and(ctx.fresh)
            .and(relationship(ctx))
            .and(submission);
        Self {
            children: BTreeMap::new(),
            withdrawals: BTreeMap::new(),
            global,
        }
    }
    fn add(&mut self, fact: &'a Fact, ctx: &Context) {
        match fact {
            Fact::Right(a) => self.children.entry(a.parent).or_default().push(a),
            Fact::Withdraw(w) => {
                if let Subject::Link(id) = w.subject {
                    self.withdrawals.entry(id).or_default().push(w);
                } else if w.bars(ctx) {
                    self.global = self.global.and(w.active(ctx, None).invert());
                }
            }
        }
    }
    fn standing(&self, a: &Allocation, ctx: &Context) -> Truth {
        self.withdrawals
            .get(&a.id)
            .into_iter()
            .flatten()
            .fold(a.standing, |s, w| {
                s.and(w.active(ctx, Some(a.issuer)).invert())
            })
    }
}

#[derive(Clone, Default)]
struct Path<'a> {
    chain: Vec<&'a Allocation>,
    holders: Vec<u64>,
    standing: Option<Truth>,
}
impl<'a> Path<'a> {
    fn extend(&mut self, a: &'a Allocation, index: &Index<'_>, ctx: &Context) -> Truth {
        let valid = self
            .chain
            .last()
            .map_or(a.holder == ctx.request.represented, |p| a.extends(p))
            && !self.holders.contains(&a.holder)
            && a.until.includes(ctx.cut);
        let standing = self
            .standing
            .unwrap_or(Truth::Yes)
            .and(Truth::check(valid))
            .and(index.standing(a, ctx));
        self.standing = Some(standing);
        self.holders.push(a.holder);
        self.chain.push(a);
        standing.and(Truth::check(a.permits(&ctx.request, &self.holders)))
    }
}
/// Next operation blocked by a deterministic resource ceiling.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pending {
    /// Index the next canonical fact by zero-based position.
    Index(u64),
    /// Visit this allocation.
    Visit(u64),
    /// Resolve the verdict.
    Resolve,
    /// Emit the full diagnostic receipt.
    Output,
}

#[derive(Default)]
pub(super) struct Trace {
    pub spent: u64,
    pub indexed: u64,
    pub visits: Vec<(u64, Truth)>,
    pub support: Vec<u64>,
    pub depth: u64,
    pub sufficient: bool,
    pub global: Option<Truth>,
    pub pending: Option<Pending>,
}
impl Trace {
    fn charge(&mut self, ctx: &Context, cost: u64, next: Pending) -> bool {
        if let Some(new) = self.spent.checked_add(cost).filter(|n| *n <= ctx.fuel) {
            self.spent = new;
            true
        } else {
            self.pending = Some(next);
            false
        }
    }
}

fn traverse(ctx: &Context, index: &Index<'_>, trace: &mut Trace) -> Truth {
    let mut routes = if ctx.closed { Truth::No } else { Truth::Open };
    let retained = retention(ctx);
    trace.global = Some(retained.unwrap_or(index.global));
    trace.sufficient = retained.is_some_and(|s| s != Truth::Open)
        || retained.is_none() && index.global == Truth::No;
    let mut stack = Vec::new();
    for root in index.children.get(&None).into_iter().flatten().rev() {
        stack.push((*root, Path::default()));
    }
    while let Some((a, mut path)) = stack.pop() {
        let cost = if a.parent.is_some() {
            ctx.accounting
        } else {
            1
        };
        if !trace.charge(ctx, cost, Pending::Visit(a.id)) {
            return Truth::Open;
        }
        let route = path.extend(a, index, ctx);
        trace.visits.push((a.id, route));
        trace.depth = trace
            .depth
            .max(u64::try_from(path.chain.len().saturating_sub(1)).unwrap_or(u64::MAX));
        routes = routes.or(route);
        if retained.is_none()
            && route == Truth::Yes
            && index.global == Truth::Yes
            && trace.support.is_empty()
        {
            trace.support = path.chain.iter().map(|p| p.id).collect();
            trace.sufficient = true;
        }
        if path.chain.len() <= 16 {
            for child in index.children.get(&Some(a.id)).into_iter().flatten().rev() {
                stack.push((*child, path.clone()));
            }
        }
    }
    let result = retained.unwrap_or_else(|| index.global.and(routes));
    trace.sufficient = result != Truth::Open;
    result
}

/// Evaluate every reachable route in canonical depth-first order.
/// # Errors
/// Returns an evaluator failure if no bounded receipt fits.
pub fn evaluate(input: &EvaluationV1) -> Result<DecisionReceipt, EvaluationError> {
    let ctx = &input.context;
    let mut trace = Trace::default();
    let mut index = Index::new(ctx);
    for fact in &input.facts {
        if !trace.charge(ctx, 1, Pending::Index(trace.indexed)) {
            return DecisionReceipt::finish(input, Judgment::Underdetermined, trace);
        }
        trace.indexed = trace
            .indexed
            .checked_add(1)
            .ok_or(EvaluationError::EvaluatorFailure)?;
        index.add(fact, ctx);
    }
    let result = traverse(ctx, &index, &mut trace);
    let judgment = if trace.pending.is_none() && trace.charge(ctx, 1, Pending::Resolve) {
        result.verdict()
    } else {
        Judgment::Underdetermined
    };
    DecisionReceipt::finish(input, judgment, trace)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn contradiction_is_scoped() {
        assert_eq!(Truth::Conflict.or(Truth::Yes), Truth::Yes);
        assert_eq!(Truth::Conflict.and(Truth::No), Truth::No);
        assert_eq!(Truth::Conflict.or(Truth::Open), Truth::Conflict);
    }
}
