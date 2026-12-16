//! Independent finite possible-world instrument. Only the adapter below knows the core.
use super::{Truth, World};
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Evidence {
    Positive,
    Negative,
    Neither,
    Both,
}

fn compatible(report: Evidence, value: bool) -> bool {
    match report {
        Evidence::Positive => value,
        Evidence::Negative => !value,
        Evidence::Neither => true,
        Evidence::Both => false,
    }
}

// Worlds encode [route U, route V, missing alternative, global clearance,
// freshness]. Only decisive contradictions constrain the relevant slice.
// Ignore an inconsistent route only with a certain witness or a settled veto.
fn enumerate(facts: [Evidence; 5]) -> &'static str {
    use Evidence::{Both, Negative, Positive};
    let [left, right, extra, clear, fresh] = facts;
    let routes = [left, right, extra];
    let veto = clear == Negative || fresh == Negative || routes == [Negative; 3];
    let witnessed = routes.contains(&Positive);
    let mut possible = [false; 2];
    for bits in 0_u8..32 {
        let world = [1, 2, 4, 8, 16].map(|mask| bits & mask != 0);
        if facts
            .into_iter()
            .zip(world)
            .enumerate()
            .any(|(index, (report, value))| {
                let irrelevant = report == Both && (veto || (index < 3 && witnessed));
                !irrelevant && !compatible(report, value)
            })
        {
            continue;
        }
        let [a, b, c, coverage, current] = world;
        let permitted = (a || b || c) && coverage && current;
        possible[usize::from(permitted)] = true;
    }
    match possible {
        [false, false] => "Inconsistent",
        [true, false] => "Denied",
        [false, true] => "Authorized",
        [true, true] => "Underdetermined",
    }
}

#[test]
fn all_finite_worlds() {
    use Evidence::{Both, Negative, Neither, Positive};
    let convert = |value| match value {
        Positive => Truth::Yes,
        Negative => Truth::No,
        Neither => Truth::Open,
        Both => Truth::Conflict,
    };
    let mut comparisons = 0;
    for mut n in 0_usize..512 {
        let mut next = || {
            let value = [Positive, Negative, Neither, Both][n % 4];
            n /= 4;
            value
        };
        let (a, b, clear, fresh) = (next(), next(), next(), next());
        let extra = if n == 0 { Negative } else { Neither };
        let facts = [a, b, extra, clear, fresh];
        let mut w = World::two();
        w.rights[2].standing = convert(a);
        w.rights[4].standing = convert(b);
        w.ctx.closed = extra == Negative;
        w.ctx.clearance = convert(clear);
        w.ctx.fresh = convert(fresh);
        assert_eq!(
            format!("{:?}", w.run().judgment()),
            enumerate(facts),
            "{facts:?}"
        );
        comparisons += 1;
    }
    assert_eq!(comparisons, 512);
}
