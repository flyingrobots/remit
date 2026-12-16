//! [AI] This module owns the v1 projection of facts established outside the port.
use reference::{
    Allocation, Boundary, Context, Cut, EvaluationError, Fact, Materials, Mode, Permission, Policy,
    Request, Scope, Subject, Truth, Verifier, Withdrawal,
};
use sha2::{Digest, Sha256};

pub(super) struct Basis<'a> {
    pub delivery: &'a str,
    pub ctx: Context,
    pub facts: Vec<Fact>,
}

impl Verifier for Basis<'_> {
    fn authenticate(&self, bytes: &[u8]) -> Result<Materials, EvaluationError> {
        if self.delivery.as_bytes() != bytes {
            return Err(EvaluationError::InvalidWitness);
        }
        Ok(Materials {
            context: self.ctx,
            facts: self.facts.clone(),
        })
    }
}

pub(super) fn cut(authority: u64) -> Cut {
    Cut {
        authority,
        application: 1,
    }
}

pub(super) fn base(profile: &str) -> Context {
    Context {
        request: Request {
            actor: 3,
            represented: 1,
            permission: Permission::Submit,
            scope: Scope {
                resources: 1,
                audience: 4,
                purpose: 1,
                package: 1,
                basis: 1,
                parent: None,
                target: 7,
                budget: 10,
            },
            payload: None,
            subject: [0; 32],
        },
        policy: Policy {
            law: Sha256::digest(b"d1.e1.registered").into(),
            epoch: 1,
            owner: 1,
            forbidden: 0,
            retain: false,
            fuel: 4096,
        },
        cut: cut(2),
        mode: Mode::New,
        boundary: Boundary::Admission,
        profile: Sha256::digest(profile.as_bytes()).into(),
        closed: false,
        clearance: Truth::Open,
        fresh: Truth::Yes,
        submission: Truth::Yes,
        observation: None,
        admission: None,
        fuel: 4096,
        output: 131_072,
        accounting: 1,
    }
}

fn rights(scope: Scope, residual: Truth) -> [Allocation; 5] {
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
    let arm = Allocation {
        id: 2,
        parent: Some(1),
        holder: 2,
        depth: 3,
        ..root
    };
    let leaf = Allocation {
        id: 3,
        parent: Some(2),
        issuer: 2,
        holder: 3,
        exercise: 2,
        transfer: 0,
        depth: 2,
        standing: residual,
        ..root
    };
    [
        root,
        arm,
        leaf,
        Allocation {
            id: 4,
            holder: 5,
            ..arm
        },
        Allocation {
            id: 5,
            parent: Some(4),
            issuer: 5,
            standing: Truth::Yes,
            ..leaf
        },
    ]
}

fn revoke(id: u64, by: u64, subject: Subject) -> Fact {
    Fact::Withdraw(Withdrawal {
        id,
        by,
        subject,
        resources: 1,
        issued: cut(2),
        effective: cut(2),
        lost: None,
        jurisdiction: Truth::Yes,
        standing: Truth::Yes,
    })
}

impl<'a> Basis<'a> {
    // A question mark denotes an unobserved range, never an alleged event.
    pub(super) fn probe(delivery: &'a str) -> Self {
        let [w, v, b] = *<&[u8; 3]>::try_from(delivery.as_bytes()).unwrap();
        Self::project(delivery, base(delivery), [b'1', b'0', w, v, b])
    }

    pub(super) fn project(delivery: &'a str, mut ctx: Context, ranges: [u8; 5]) -> Self {
        let [initial, retired, withdrawal, alternative, bar] = ranges;
        ctx.closed = matches!(initial, b'0' | b'1' | b'J')
            && retired == b'0'
            && matches!(alternative, b'0' | b'1');
        ctx.clearance = if bar == b'?' { Truth::Open } else { Truth::Yes };
        // Residual standing excludes withdrawals supplied as facts. A missing
        // range withholds positive standing only from the link it can affect.
        let residual = if withdrawal == b'?' {
            Truth::Open
        } else {
            Truth::Yes
        };
        let [root, arm, leaf, second, other] = rights(ctx.request.scope, residual);
        let mut facts = Vec::new();
        if initial == b'J' {
            facts.push(Fact::Right(Allocation {
                id: 6,
                holder: 4,
                exercise: 4,
                transfer: 0,
                ..root
            }));
        }
        if initial == b'1' {
            facts.extend([root, arm, leaf].map(Fact::Right));
            if alternative == b'1' {
                facts.extend([second, other].map(Fact::Right));
            }
        }
        if withdrawal == b'1' {
            facts.push(revoke(7, 2, Subject::Link(3)));
        }
        if bar == b'1' {
            facts.push(revoke(8, 1, Subject::Capability(Permission::Submit)));
        }
        if bar == b'p' {
            facts.push(revoke(9, 1, Subject::Principal(3)));
        }
        Self {
            delivery,
            ctx,
            facts,
        }
    }
}
