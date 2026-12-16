//! [AI] Offline verifier-port experiment against the unmodified reference.
#![forbid(unsafe_code)]
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test fixtures fail loudly"
)]

#[path = "coverage/projection.rs"]
mod projection;

use projection::Basis;
use reference::{EvaluationV1, Fact, Judgment, Subject, Truth, Verifier, evaluate};

// Table 5. Each question keeps a known grant of U and varies W, V and B only.
fn check(view: &str, expected: Judgment, closed: bool, u: Truth, clear: Truth) {
    let basis = Basis::probe(view);
    let normalized = basis
        .authenticate(basis.delivery.as_bytes())
        .expect("representable premises");
    let ctx = normalized.context;
    assert_eq!(
        (ctx.closed, ctx.clearance, ctx.fresh, ctx.submission),
        (closed, clear, Truth::Yes, Truth::Yes)
    );
    let ids: Vec<_> = normalized
        .facts
        .iter()
        .filter_map(|f| match f {
            Fact::Right(a) => Some(a.id),
            Fact::Withdraw(_) => None,
        })
        .collect();
    assert_eq!(
        ids,
        if view == "?10" {
            vec![1, 2, 3, 4, 5]
        } else {
            vec![1, 2, 3]
        }
    );
    let withdrawals: Vec<_> = normalized
        .facts
        .iter()
        .filter_map(|f| match f {
            Fact::Withdraw(w) => Some(w.subject),
            Fact::Right(_) => None,
        })
        .collect();
    assert_eq!(
        withdrawals,
        if view.starts_with('1') {
            vec![Subject::Link(3)]
        } else {
            vec![]
        }
    );
    let residual = normalized.facts.iter().find_map(|f| match f {
        Fact::Right(a) if a.id == 3 => Some(a.standing),
        _ => None,
    });
    assert_eq!(
        residual,
        Some(if view.starts_with('?') {
            Truth::Open
        } else {
            Truth::Yes
        })
    );
    let input = EvaluationV1::load(&basis, basis.delivery.as_bytes()).unwrap();
    let receipt = evaluate(&input).unwrap();
    assert_eq!(
        receipt.visits().iter().find(|(id, _)| *id == 3),
        Some(&(3, u))
    );
    assert_eq!(receipt.judgment(), expected);
    assert_eq!(
        receipt.path(),
        if view == "?10" { &[1, 4, 5][..] } else { &[] }
    );
    assert!(reference::verify(&input, receipt.canonical()).unwrap());
}

#[test]
fn closed_routes_do_not_determine_link_standing() {
    check(
        "?00",
        Judgment::Underdetermined,
        true,
        Truth::Open,
        Truth::Yes,
    );
    check("?10", Judgment::Authorized, true, Truth::Open, Truth::Yes);
}

#[test]
fn an_established_withdrawal_survives_two_different_gaps() {
    check(
        "1?0",
        Judgment::Underdetermined,
        false,
        Truth::No,
        Truth::Yes,
    );
    check("10?", Judgment::Denied, true, Truth::No, Truth::Open);
}

#[path = "coverage/host.rs"]
mod host;

#[test]
fn admission_uses_the_owners_end_not_the_producers_list() {
    use sha2::{Digest, Sha256};
    use std::fmt::Write;
    let target = "d1.e1.registered.base.2.1";
    let records = [
        "u/1/a1,a2,a3/2/-/end",
        "r/1/-/2/-/end",
        "w/1/-/2/x7/end",
        "v/1/-/2/a4,a5/end",
        "b/1/-/2/-/end",
    ];
    let mut trust = target.to_owned();
    for source in records {
        let (name, _) = source.split_once('/').unwrap();
        let pin = Sha256::digest(format!("{target}|{source}"));
        write!(trust, " {name}={pin:x}").unwrap();
    }
    let input = format!("report.6.2.uw fresh.2 {}", records.join(" "));
    let obs = host::observe(&trust, &input).expect("bound originals");
    assert_eq!(
        obs.premises,
        "10110\t111110\treport.6.2.uw=office.false\tevaluate"
    );
    assert_eq!(obs.diagnostic, None);
    assert_eq!(
        obs.ledger,
        "testimony,admitted,admitted,admitted,admitted,admitted,admitted"
    );
    let basis = obs.basis.unwrap();
    assert!(matches!(
        basis.authenticate(b"other"),
        Err(reference::EvaluationError::InvalidWitness)
    ));
    let snapshot = EvaluationV1::load(&basis, input.as_bytes()).unwrap();
    let receipt = evaluate(&snapshot).unwrap();
    assert_eq!(
        (receipt.judgment(), receipt.path()),
        (Judgment::Authorized, &[1, 4, 5][..])
    );
    let tampered = input.replace("a4,a5", "-");
    assert!(matches!(host::observe(&trust, &tampered), Err("fork")));
}

#[test]
fn an_untrusted_sender_cannot_appoint_an_owner() {
    let target = "d1.e1.registered.base.2.1";
    for (untrusted, why) in [
        ("root.9", "root"),
        ("invented", "unknown"),
        ("u/1/-/2/-/end", "binding"),
    ] {
        assert_eq!(host::observe(target, untrusted).err(), Some(why));
    }
}
#[path = "coverage/driver.rs"]
mod driver;

#[test]
fn private_observations_and_restricted_bytes_are_separate() {
    let no = "d1.e1.registered.base.2.1";
    let open = driver::line(no, "fresh.2 fresh.2", 4096, 131_072);
    assert!(open.starts_with("?????\t01?110\t-\tevaluate\tadmitted,duplicate.0\tU\t1\t"));
    assert!(open.contains("\t5749544848454c44\t"));
    let bad = driver::line(no, "root.9", 4096, 131_072);
    assert!(bad.starts_with("-\t-\t-\troot\trejected\tX\t-\t-\t-\t-\t5749544848454c44\t"));
    let excess = driver::line(no, &"fresh.2 ".repeat(65), 4096, 131_072);
    assert!(excess.contains("\toversize\t"));
}
