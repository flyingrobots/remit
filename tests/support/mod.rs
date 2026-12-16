//! Synthetic immutable adapter. Only the registered fixture token is recognized.
use reference::{
    Allocation, Boundary, Context, Cut, EvaluationError, EvaluationV1, Fact, Materials, Mode,
    Permission, Policy, Request, Scope, Subject, Truth, Verifier, Withdrawal,
};
pub(super) const START: Cut = Cut {
    authority: 1,
    application: 1,
};
pub(super) const LATER: Cut = Cut {
    authority: 2,
    application: 1,
};

#[derive(Clone)]
pub(super) struct World {
    pub(super) ctx: Context,
    pub(super) rights: Vec<Allocation>,
    pub(super) reports: Vec<Withdrawal>,
}
impl Verifier for World {
    fn authenticate(&self, token: &[u8]) -> Result<Materials, EvaluationError> {
        if token != b"registered" {
            return Err(EvaluationError::InvalidWitness);
        }
        Ok(Materials {
            context: self.ctx,
            facts: self
                .rights
                .iter()
                .copied()
                .map(Fact::Right)
                .chain(self.reports.iter().copied().map(Fact::Withdraw))
                .collect(),
        })
    }
}
impl World {
    pub(super) fn input(&self) -> Result<EvaluationV1, EvaluationError> {
        EvaluationV1::load(self, b"registered")
    }
    #[cfg(test)]
    pub(super) fn run(&self) -> reference::DecisionReceipt {
        reference::evaluate(&self.input().unwrap()).unwrap()
    }
    pub(super) fn withdraw(&mut self, subject: Subject) {
        self.reports.push(Withdrawal {
            id: 1000_u64.saturating_add(u64::try_from(self.reports.len()).unwrap_or(u64::MAX)),
            by: 1,
            subject,
            resources: 1,
            issued: START,
            effective: START,
            lost: None,
            jurisdiction: Truth::Yes,
            standing: Truth::Yes,
        });
    }
    pub(super) fn two() -> Self {
        let (ctx, rights) = Self::parts();
        let [_, branch, leaf] = rights;
        let mut w = Self {
            ctx,
            rights: rights.to_vec(),
            reports: vec![],
        };
        w.rights.extend([
            Allocation {
                id: 4,
                holder: 5,
                ..branch
            },
            Allocation {
                id: 5,
                parent: Some(4),
                issuer: 5,
                ..leaf
            },
        ]);
        w
    }
    pub(super) fn base() -> Self {
        let (ctx, rights) = Self::parts();
        Self {
            ctx,
            rights: rights.to_vec(),
            reports: vec![],
        }
    }
    fn parts() -> (Context, [Allocation; 3]) {
        let scope = Scope {
            resources: 1,
            audience: 4,
            purpose: 1,
            package: 1,
            basis: 1,
            parent: None,
            target: 7,
            budget: 10,
        };
        let request = Request {
            actor: 3,
            represented: 1,
            permission: Permission::Submit,
            scope,
            payload: None,
            subject: [0; 32],
        };
        let ctx = Context {
            request,
            policy: Policy {
                law: [1; 32],
                epoch: 1,
                owner: 1,
                forbidden: 0,
                retain: false,
                fuel: 4096,
            },
            cut: START,
            mode: Mode::New,
            boundary: Boundary::Admission,
            profile: [2; 32],
            closed: true,
            clearance: Truth::Yes,
            fresh: Truth::Yes,
            submission: Truth::Yes,
            observation: None,
            admission: None,
            fuel: 4096,
            output: 131_072,
            accounting: 1,
        };
        let root = Allocation {
            id: 1,
            parent: None,
            issuer: 1,
            holder: 1,
            exercise: 10,
            transfer: 10,
            depth: 4,
            until: Cut {
                authority: 99,
                application: 99,
            },
            scope,
            standing: Truth::Yes,
        };
        (
            ctx,
            [
                root,
                Allocation {
                    id: 2,
                    parent: Some(1),
                    holder: 2,
                    depth: 3,
                    ..root
                },
                Allocation {
                    id: 3,
                    parent: Some(2),
                    issuer: 2,
                    holder: 3,
                    exercise: 2,
                    transfer: 0,
                    depth: 2,
                    ..root
                },
            ],
        )
    }
    pub(super) fn root() -> Self {
        let mut w = Self::base();
        w.ctx.request.actor = 1;
        w.rights.truncate(1);
        w
    }
}
