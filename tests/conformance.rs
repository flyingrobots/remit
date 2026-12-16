#![forbid(unsafe_code)]
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    reason = "fixture builders use frozen table positions and fail loudly"
)]
mod support;
use reference::{Allocation, Boundary, Judgment, Mode, Observation, Permission, Subject, Truth};
use support::{LATER, START, World};

use proptest::prelude::*;
use reference::{
    Admission, DecisionReceipt, Disclosure, EvaluationError, EvaluationV1, Payload, Projection,
    evaluate, explain, request_id, verify,
};

fn answer(id: &str) -> &'static str {
    include_str!("../answers.tsv")
        .lines()
        .find_map(|line| {
            let mut fields = line.split('\t');
            if fields.next() == Some(id) {
                fields.nth(1)
            } else {
                None
            }
        })
        .unwrap()
}
fn check(id: &str, w: &World) -> DecisionReceipt {
    let r = w.run();
    assert_eq!(format!("{:?}", r.judgment()), answer(id), "{id}");
    assert!(verify(&w.input().unwrap(), r.canonical()).unwrap());
    r
}

#[test]
fn separate_consequences() {
    let mut root = World::root();
    check("A01", &root);
    root.ctx.request.permission = Permission::Propose;
    check("A19", &root);
    let mut proposal = World::base();
    for a in &mut proposal.rights {
        a.exercise ^= 3;
        if a.transfer != 0 {
            a.transfer ^= 3;
        }
    }
    check("A03", &proposal);
    proposal.ctx.request.permission = Permission::Propose;
    check("A02", &proposal);
    let mut w = World::base();
    check("A04", &w);
    w.ctx.request.permission = Permission::Apply;
    check("A05", &w);
    let mut jim = World::root();
    jim.rights[0].holder = 4;
    jim.rights[0].exercise = 4;
    jim.rights[0].transfer = 0;
    jim.ctx.request.actor = 4;
    jim.ctx.request.represented = 4;
    check("A20", &jim);
    jim.ctx.request.permission = Permission::Apply;
    check("A06", &jim);
    jim.ctx.submission = Truth::Open;
    check("A07", &jim);
}
#[test]
fn transfer_checks_payload() {
    let mut w = World::base();
    w.ctx.request.permission = Permission::Delegate;
    w.ctx.request.payload = Some(Payload {
        recipient: 4,
        rights: 2,
        depth: 0,
    });
    check("A09", &w);
    w.rights[2].exercise = 8;
    w.rights[2].transfer = 2;
    w.rights[2].depth = 1;
    check("A08", &w);
    w.ctx.request.payload.as_mut().unwrap().rights = 4;
    check("A10", &w);
    w.ctx.request.permission = Permission::Submit;
    w.ctx.request.payload = None;
    w.ctx.request.actor = 4;
    w.rights.push(Allocation {
        id: 4,
        parent: Some(3),
        issuer: 3,
        holder: 4,
        exercise: 2,
        transfer: 0,
        depth: 0,
        ..w.rights[2]
    });
    check("A18", &w);
}
#[test]
fn scope_and_identity() {
    let mut w = World::base();
    w.rights[2].scope.resources = 3;
    check("A11", &w);
    let mut w = World::base();
    w.ctx.request.scope.audience = 5;
    check("A12", &w);
    let mut w = World::base();
    w.ctx.request.scope.purpose = 2;
    check("A13", &w);
    let mut w = World::base();
    w.ctx.request.actor = 4;
    check("A14", &w);
    w.ctx.request.actor = 7;
    check("A15", &w);
    let mut w = World::base();
    w.ctx.request.scope.budget = 11;
    check("A16", &w);
    let mut w = World::base();
    w.rights[0].scope.resources = 3;
    w.rights[1].scope.resources = 3;
    check("A17", &w);
}
#[test]
fn delegation_graph() {
    let mut w = World::two();
    check("B01", &w);
    w.withdraw(Subject::Link(3));
    assert_eq!(check("B02", &w).path(), [1, 4, 5]);
    w.withdraw(Subject::Link(5));
    check("B03", &w);
    let mut w = World::two();
    w.withdraw(Subject::Capability(Permission::Submit));
    check("B04", &w);
    let mut w = World::two();
    w.withdraw(Subject::Principal(3));
    check("B05", &w);
    w.reports[0].resources = 2;
    check("B06", &w);
    let mut w = World::two();
    w.rights[3].parent = Some(2);
    w.rights[3].issuer = 2;
    w.rights[3].depth = 2;
    w.rights[4].depth = 1;
    assert_eq!(w.run().path(), [1, 2, 3]);
    w.withdraw(Subject::Link(2));
    check("B07", &w);
    w.reports.clear();
    w.rights.remove(2);
    w.rights[3].holder = 2;
    w.rights[3].exercise = 10;
    w.rights[3].transfer = 10;
    w.rights.push(Allocation {
        id: 6,
        parent: Some(5),
        issuer: 2,
        holder: 3,
        depth: 0,
        exercise: 2,
        transfer: 0,
        ..w.rights[3]
    });
    check("B08", &w);
    let mut w = World::two();
    w.rights[0].scope.resources = 3;
    w.rights[0].scope.purpose = 3;
    w.rights[1].scope.purpose = 3;
    w.rights[2].scope.purpose = 2;
    w.rights[3].scope.resources = 2;
    w.rights[4].scope.resources = 2;
    check("B09", &w);
}
#[test]
fn coverage_and_priority() {
    let mut w = World::base();
    w.rights[2].standing = Truth::Conflict;
    check("B10", &w);
    let mut w = World::two();
    w.rights[2].standing = Truth::Conflict;
    check("B11", &w);
    w.rights[4].standing = Truth::Open;
    assert_eq!(w.run().judgment(), Judgment::Inconsistent);
    let mut w = World::base();
    w.rights.pop();
    w.ctx.closed = false;
    check("B12", &w);
    w.ctx.policy.forbidden = 2;
    check("B15", &w);
    let mut w = World::base();
    w.ctx.clearance = Truth::Open;
    check("B13", &w);
    w.ctx.clearance = Truth::Conflict;
    check("B14", &w);
    let mut w = World::base();
    w.rights.remove(0);
    w.ctx.closed = false;
    check("B16", &w);
    w.ctx.closed = true;
    check("B21", &w);
    assert!(matches!(
        EvaluationV1::load(&w, b"unknown"),
        Err(EvaluationError::InvalidWitness)
    ));
}
#[test]
fn jurisdiction_at_withdrawal() {
    let mut w = World::base();
    w.withdraw(Subject::Link(3));
    w.reports[0].by = 5;
    check("B18", &w);
    w.reports[0].by = 2;
    w.reports[0].jurisdiction = Truth::Open;
    check("B19", &w);
    w.reports[0].jurisdiction = Truth::Yes;
    check("B20", &w);
    w.reports[0].subject = Subject::Capability(Permission::Submit);
    assert_eq!(w.run().judgment(), Judgment::Authorized);
    w.reports[0].subject = Subject::Link(3);
    w.ctx.cut = LATER;
    w.reports[0].lost = Some(START);
    w.reports[0].issued = LATER;
    w.reports[0].effective = LATER;
    assert_eq!(w.run().judgment(), Judgment::Authorized);
    w.reports[0].lost = Some(LATER);
    w.reports[0].issued = START;
    w.reports[0].effective = START;
    assert_eq!(w.run().judgment(), Judgment::Denied);
    w.withdraw(Subject::Reinstate(1000));
    w.reports[1].by = 2;
    assert_eq!(w.run().judgment(), Judgment::Denied);
    let mut w = World::two();
    w.withdraw(Subject::Link(1));
    assert_eq!(w.run().judgment(), Judgment::Denied);
}

fn later() -> World {
    let mut w = World::base();
    w.ctx.cut = LATER;
    w.withdraw(Subject::Link(3));
    w.reports[0].effective = LATER;
    w
}
#[test]
fn joint_frontier() {
    let earlier = World::base();
    let saved = earlier.input().unwrap();
    let original = check("A04", &earlier);
    let mut w = later();
    let denied = check("C02", &w);
    check("C10", &w);
    assert!(verify(&saved, original.canonical()).unwrap());
    assert!(!verify(&saved, denied.canonical()).unwrap());
    let replay = evaluate(&saved).unwrap();
    assert!(verify(&saved, replay.canonical()).unwrap());
    assert_eq!(format!("{:?}", replay.judgment()), answer("C01"));
    assert_eq!(replay.identity(), original.identity());
    w.ctx.cut = reference::Cut {
        authority: 1,
        application: 2,
    };
    check("C06", &w);
    w.ctx.cut = LATER;
    w.reports[0].standing = Truth::Open;
    check("C07", &w);
    let mut w = World::base();
    w.ctx.mode = Mode::Reassess;
    w.ctx.policy.epoch = 2;
    w.ctx.policy.forbidden = 2;
    assert_ne!(check("C08", &w).identity(), original.identity());
    let mut w = World::base();
    w.ctx.fresh = Truth::Open;
    check("C11", &w);
}
#[test]
fn retention_and_recheck() {
    let mut w = later();
    w.ctx.mode = Mode::Retained;
    w.ctx.boundary = Boundary::Execution;
    w.ctx.policy.retain = true;
    check("C05", &w);
    let mut prior = World::base();
    prior.ctx.policy.retain = true;
    w.ctx.admission = Some(Admission {
        request: request_id(&w.ctx.request),
        policy: prior.ctx.policy,
        decision: prior.run().identity(),
        cut: START,
        boundary: Boundary::Execution,
        valid: Truth::Yes,
    });
    check("C03", &w);
    w.ctx.request.subject = [9; 32];
    check("C12", &w);
    w.ctx.request.subject = [0; 32];
    w.ctx.policy.retain = false;
    w.ctx.admission.as_mut().unwrap().policy.retain = false;
    check("C04", &w);
    w.ctx.boundary = Boundary::Commit;
    check("G04", &w);
    let mut w = World::base();
    w.ctx.boundary = Boundary::Commit;
    check("G05", &w);
}
#[test]
fn deliveries_and_accounting() {
    let mut w = World::base();
    let original = w.run();
    w.rights.reverse();
    assert_eq!(check("D01", &w).identity(), original.identity());
    w.rights.push(w.rights[0]);
    assert_eq!(check("D02", &w).identity(), original.identity());
    assert_eq!(check("D03", &w).canonical(), original.canonical());
    w.ctx.accounting = 2;
    let v2 = check("D06", &w);
    assert_eq!(v2.spent(), original.spent() + 2);
    assert_ne!(v2.identity(), original.identity());
    let mut w = World::root();
    let before = w.run();
    w.ctx.fuel = 3;
    let exact = check("D04", &w);
    assert_ne!(exact.identity(), before.identity());
    assert_eq!(exact.spent(), 3);
    w.ctx.fuel = 2;
    let short = check("D05", &w);
    assert_eq!(short.spent(), 2);
    assert!(short.sufficient() && short.exhausted());
}
#[test]
fn fanout() {
    let mut w = World::base();
    for i in 1..32 {
        w.rights.push(Allocation {
            id: 2 * i + 2,
            holder: 10 + i,
            ..w.rights[1]
        });
        w.rights.push(Allocation {
            id: 2 * i + 3,
            issuer: 10 + i,
            parent: Some(2 * i + 2),
            ..w.rights[2]
        });
    }
    assert_eq!(check("D14", &w).spent(), 131);
    w.ctx.fuel = 66;
    let r = check("D07", &w);
    assert!(!r.sufficient());
    assert_eq!(r.spent(), 66);
    w.rights.reverse();
    assert_eq!(check("D08", &w).identity(), r.identity());
}
#[test]
fn diagnostic_exhaustion() {
    let mut w = World::root();
    for id in 2..=64 {
        w.rights.push(Allocation {
            id,
            parent: Some(1),
            holder: id,
            depth: 0,
            ..w.rights[0]
        });
    }
    for (fuel, proof) in [(64, false), (65, true)] {
        w.ctx.fuel = fuel;
        let r = w.run();
        assert_eq!(r.judgment(), Judgment::Underdetermined);
        assert!(r.exhausted());
        assert_eq!(r.sufficient(), proof);
    }
}
#[test]
fn typed_failures() {
    let mut w = World::base();
    w.rights.resize(257, w.rights[0]);
    assert!(matches!(w.input(), Err(EvaluationError::Unsupported)));
    let mut w = World::base();
    w.ctx.accounting = 3;
    assert!(matches!(w.input(), Err(EvaluationError::Unsupported)));
    w.ctx.accounting = 1;
    w.ctx.output = 0;
    assert!(matches!(
        evaluate(&w.input().unwrap()),
        Err(EvaluationError::EvaluatorFailure)
    ));
    w.ctx.request.permission = Permission::Delegate;
    assert!(matches!(w.input(), Err(EvaluationError::Malformed)));
}
#[test]
fn follow_is_not_direct() {
    let mut w = World::base();
    w.ctx.observation = Some(Observation {
        basis: 1,
        parent: 6,
        child: 8,
        complete: Truth::Yes,
        proof: [7; 32],
    });
    check("E02", &w);
    w.ctx.request.scope.parent = Some(6);
    for a in &mut w.rights {
        a.scope.parent = Some(6);
    }
    check("E01", &w);
    w.ctx.observation.as_mut().unwrap().child = 7;
    check("E03", &w);
    w.ctx.observation.as_mut().unwrap().complete = Truth::Open;
    check("E04", &w);
    w.ctx.observation.as_mut().unwrap().complete = Truth::Yes;
    w.ctx.observation.as_mut().unwrap().basis = 2;
    check("E05", &w);
    w.ctx.observation = None;
    check("E14", &w);
}
#[test]
fn support_vs_evaluation() {
    let mut w = World::base();
    let first = w.run();
    w.withdraw(Subject::Principal(3));
    w.reports[0].resources = 2;
    let other = w.run();
    assert!(first.same_support(&other));
    assert_ne!(first.identity(), other.identity());
    let mut alt = World::two();
    alt.rights.drain(1..3);
    assert!(!first.same_support(&alt.run()));
    for principal in [6, 7] {
        w.withdraw(Subject::Principal(principal));
        w.reports.last_mut().unwrap().standing = Truth::Conflict;
    }
    assert_eq!(w.run().judgment(), Judgment::Authorized);
}
#[test]
fn golden_bytes() {
    use std::fmt::Write;
    fn hex(bytes: &[u8]) -> String {
        let mut s = String::new();
        for b in bytes {
            write!(s, "{b:02x}").unwrap();
        }
        s
    }
    for (w, bytes) in [
        (World::root(), include_str!("root.hex")),
        (World::base(), include_str!("base.hex")),
    ] {
        let receipt = w.run();
        let mut vectors = bytes.lines();
        assert_eq!(hex(&request_id(&w.ctx.request)), vectors.next().unwrap());
        let expected = vectors.next().unwrap();
        assert_eq!(hex(receipt.canonical()), vectors.next().unwrap());
        assert_eq!(hex(&receipt.identity()), expected);
        let mut altered = receipt.canonical().to_vec();
        *altered.last_mut().unwrap() ^= 1;
        assert!(!verify(&w.input().unwrap(), &altered).unwrap());
    }
}
struct Privacy(bool);
impl Disclosure for Privacy {
    fn projection(&self) -> Projection {
        if self.0 {
            Projection::Verdict
        } else {
            Projection::Restricted
        }
    }
}
#[test]
fn twins() {
    let mut open = World::base();
    open.ctx.clearance = Truth::Open;
    let mut alice = open.clone();
    alice.ctx.cut = LATER;
    check("F10", &alice);
    check("F11", &later());
    let mut conflict = World::base();
    conflict.rights[2].standing = Truth::Conflict;
    for (id, w) in [
        ("F01", World::base()),
        ("F02", World::two()),
        ("F03", later()),
        ("F04", open.clone()),
        ("F05", conflict),
    ] {
        assert_eq!(
            explain(Some(&w.run()), &Privacy(false)),
            answer(id).as_bytes()
        );
    }
    assert_eq!(explain(None, &Privacy(false)), answer("F07").as_bytes());
    assert_eq!(
        explain(Some(&later().run()), &Privacy(true)),
        answer("F08").as_bytes()
    );
    assert_eq!(
        explain(Some(&open.run()), &Privacy(true)),
        answer("F09").as_bytes()
    );
}
proptest! {
    #[test]
    fn finite_scope(parent in 1_u64..256,child in 1_u64..256){
        let mut w=World::base();for a in &mut w.rights{a.scope.resources=parent;}
        w.rights[2].scope.resources=child;w.ctx.request.scope.resources=child;
        prop_assert_eq!(w.run().judgment()==Judgment::Authorized,child & !parent==0);
    }
    #[test]
    fn permutation_replay_and_withdrawals(order in prop::collection::vec(0_usize..5,5),mask in 0_u8..4,dup in 0_usize..5){
        let mut w=World::two();let historic=w.clone();let first=w.run();
        if mask&1!=0{w.withdraw(Subject::Link(3));}
        if mask&2!=0{w.withdraw(Subject::Link(5));}
        let changed=w.run();
        for (i,j) in order.into_iter().enumerate(){w.rights.swap(i,j);}
        w.rights.push(w.rights[dup]);w.reports.reverse();
        prop_assert_eq!(w.run().identity(),changed.identity());
        prop_assert_eq!(changed.judgment()==Judgment::Denied,mask==3);
        prop_assert!(verify(&historic.input().unwrap(),first.canonical()).unwrap());
    }
}
#[path = "support/oracle.rs"]
mod oracle;

#[test]
fn output_ceiling_retains_exhaustion() {
    let mut w = World::root();
    w.ctx.output = 256;
    let result =
        evaluate(&w.input().unwrap()).map(|r| (r.judgment(), r.exhausted(), r.sufficient()));
    assert_eq!(result, Ok((Judgment::Underdetermined, true, true)));
}
#[test]
fn concurrent_issuer_loss_is_not_proven() {
    let mut w = later();
    w.reports[0].by = 2;
    w.reports[0].issued = LATER;
    w.reports[0].lost = Some(reference::Cut {
        authority: 1,
        application: 2,
    });
    assert_eq!(w.run().judgment(), Judgment::Underdetermined);
}
#[test]
fn later_withdrawal_does_not_rewrite_history() {
    let mut w = later();
    w.ctx.cut = START;
    assert_eq!(w.run().judgment(), Judgment::Authorized);
}
#[test]
fn replay_rejects_substitution() {
    let w = World::base();
    let r = w.run();
    let mut variants = vec![w.clone(); 8];
    variants[0].ctx.request.actor = 6;
    variants[1].ctx.request.scope.purpose = 6;
    variants[2].ctx.request.scope.audience = 6;
    variants[3].ctx.request.scope.package = 6;
    variants[4].ctx.request.scope.parent = Some(6);
    variants[5].ctx.request.scope.budget = 6;
    variants[6].ctx.request.scope.target = 6;
    variants[7].ctx.request.scope.basis = 6;
    for other in variants {
        assert_ne!(request_id(&w.ctx.request), request_id(&other.ctx.request));
        assert!(!verify(&other.input().unwrap(), r.canonical()).unwrap());
    }
    let mut different = w.clone();
    different.ctx.accounting = 2;
    assert!(!verify(&different.input().unwrap(), r.canonical()).unwrap());
}
#[test]
fn private_error_and_hidden_permutation() {
    let mut w = World::two();
    w.rights.reverse();
    let error = EvaluationV1::load(&w, b"bad")
        .and_then(|input| evaluate(&input))
        .ok();
    assert!(error.is_none());
    assert_eq!(
        explain(error.as_ref(), &Privacy(false)),
        answer("F06").as_bytes()
    );
    assert_eq!(
        explain(Some(&w.run()), &Privacy(false)),
        answer("F06").as_bytes()
    );
}

#[test]
fn both_path_orders_and_singletons() {
    for reverse in [false, true] {
        for keep in [vec![1, 2, 3], vec![1, 4, 5], vec![1, 2, 3, 4, 5]] {
            let mut before = World::two();
            before.rights.retain(|a| keep.contains(&a.id));
            if reverse {
                before.rights.reverse();
            }
            let history = before.run();
            assert_eq!(history.judgment(), Judgment::Authorized);
            let mut after = before.clone();
            after.withdraw(Subject::Link(3));
            if keep.contains(&5) {
                assert_eq!(after.run().path(), [1, 4, 5]);
                after.ctx.clearance = Truth::Open;
                assert_eq!(after.run().judgment(), Judgment::Underdetermined);
            } else {
                assert_eq!(after.run().judgment(), Judgment::Denied);
            }
            for ban in [
                Subject::Capability(Permission::Submit),
                Subject::Principal(3),
            ] {
                let mut all = before.clone();
                all.withdraw(ban);
                assert_eq!(all.run().judgment(), Judgment::Denied);
            }
            let mut separate = before.clone();
            separate.withdraw(Subject::Principal(3));
            separate.ctx.request.actor = 1;
            assert_eq!(separate.run().judgment(), Judgment::Authorized);
            assert!(verify(&before.input().unwrap(), history.canonical()).unwrap());
        }
    }
}
#[test]
fn all_small_delivery_orders() {
    let expected = World::base().run();
    for order in [
        [0, 1, 2],
        [0, 2, 1],
        [1, 0, 2],
        [1, 2, 0],
        [2, 0, 1],
        [2, 1, 0],
    ] {
        let mut w = World::base();
        w.rights = order.map(|i| w.rights[i]).to_vec();
        for pos in 0..=3 {
            for index in 0..3 {
                let mut dup = w.clone();
                dup.rights.insert(pos, w.rights[index]);
                assert!(verify(&dup.input().unwrap(), expected.canonical()).unwrap());
            }
        }
    }
    for parent in 1..=3 {
        for child in 1..=3 {
            let mut w = World::base();
            w.rights[0].scope.resources = parent;
            w.rights[1].scope.resources = parent;
            w.rights[2].scope.resources = child;
            w.ctx.request.scope.resources = child;
            assert_eq!(
                w.run().judgment() == Judgment::Authorized,
                child & !parent == 0
            );
        }
    }
}
#[test]
fn jim_requires_own_allocation() {
    let submit = World::base().run();
    assert_eq!(submit.judgment(), Judgment::Authorized);
    let mut app = World::root();
    app.ctx.request.actor = 4;
    app.ctx.request.represented = 4;
    app.ctx.request.permission = Permission::Apply;
    app.ctx.request.subject = submit.identity();
    app.ctx.request.scope.purpose = 2;
    assert_eq!(app.run().judgment(), Judgment::Denied);
    app.rights[0].holder = 4;
    app.rights[0].exercise = 4;
    app.rights[0].transfer = 0;
    app.rights[0].scope.purpose = 2;
    assert_eq!(app.run().judgment(), Judgment::Authorized);
    app.ctx.submission = Truth::No;
    assert_eq!(app.run().judgment(), Judgment::Denied);
}
#[test]
fn compact_and_limit_replay() {
    let mut w = World::root();
    w.ctx.output = 256;
    let compact = w.run();
    assert_eq!(compact.pending(), Some(reference::Pending::Output));
    assert!(verify(&w.input().unwrap(), compact.canonical()).unwrap());
    let n = u64::try_from(compact.canonical().len()).unwrap();
    w.ctx.output = n;
    assert_eq!(w.run().canonical().len(), compact.canonical().len());
    w.ctx.output = n - 1;
    assert!(matches!(
        evaluate(&w.input().unwrap()),
        Err(EvaluationError::EvaluatorFailure)
    ));
    w.ctx.output = u64::MAX;
    w.ctx.fuel = u64::MAX;
    assert_eq!(w.run().identity(), World::root().run().identity());
}
#[test]
fn impossible_lengths_and_untrusted_input() {
    let w = World::base();
    assert!(matches!(
        EvaluationV1::load(&w, &vec![0; 65_537]),
        Err(EvaluationError::Unsupported)
    ));
    let mut w = World::base();
    w.rights[1].id = 1;
    assert!(matches!(w.input(), Err(EvaluationError::Malformed)));
    let mut w = World::base();
    w.withdraw(Subject::Link(3));
    w.reports[0].issued = LATER;
    assert!(matches!(w.input(), Err(EvaluationError::Malformed)));
}
#[test]
fn closed_cycle_without_root() {
    let mut w = World::base();
    w.rights.remove(0);
    w.rights[0].parent = Some(3);
    w.rights[0].issuer = 3;
    assert_eq!(w.run().judgment(), Judgment::Denied);
}

/// Fixture-only framing and ancestry checks. No credential verification here.
struct FixtureHost(World);
impl reference::Verifier for FixtureHost {
    fn authenticate(&self, bundle: &[u8]) -> Result<reference::Materials, EvaluationError> {
        let (header, body) = bundle
            .split_at_checked(8)
            .ok_or(EvaluationError::Malformed)?;
        let count = u64::from_be_bytes(header.try_into().map_err(|_| EvaluationError::Malformed)?);
        let bytes = count.checked_mul(2).ok_or(EvaluationError::Malformed)?;
        if usize::try_from(bytes) != Ok(body.len()) || count > 16 {
            return Err(EvaluationError::Malformed);
        }
        let mut parents = std::collections::BTreeMap::new();
        for pair in body.as_chunks::<2>().0 {
            if parents.insert(pair[0], pair[1]).is_some() {
                return Err(EvaluationError::Malformed);
            }
        }
        for id in parents.keys() {
            let mut cursor = id;
            let mut path = std::collections::BTreeSet::new();
            while let Some(parent) = parents.get(cursor) {
                if !path.insert(*cursor) {
                    return Err(EvaluationError::Malformed);
                }
                cursor = parent;
            }
            if *cursor != 0 {
                return Err(EvaluationError::Malformed);
            }
        }
        self.0.authenticate(b"registered")
    }
}
#[test]
fn host_boundaries() {
    let host = FixtureHost(World::base());
    let frame = |body: &[u8]| [&2_u64.to_be_bytes()[..], body].concat();
    assert!(EvaluationV1::load(&host, &frame(&[1, 0, 2, 1])).is_ok());
    for (id, raw) in [
        ("D09", u64::MAX.to_be_bytes().to_vec()),
        ("C15", frame(&[1, 2, 2, 1])),
    ] {
        let err = EvaluationV1::load(&host, &raw).err().unwrap();
        assert_eq!(format!("{err:?}"), answer(id));
    }
}

#[test]
fn substitute_a04_verdict() {
    // Base golden suffix has 19 words starting with the verdict.
    let w = World::base();
    let mut bytes = w.run().canonical().to_vec();
    let start = bytes.len() - 19 * 8;
    assert_eq!(bytes[start..start + 8], 1_u64.to_be_bytes());
    bytes[start..start + 8].copy_from_slice(&2_u64.to_be_bytes());
    assert!(!verify(&w.input().unwrap(), &bytes).unwrap());
}
