//! Reconstruct registered synthetic bundles and measure each pure port.
#![forbid(unsafe_code)]
#[path = "../tests/support/mod.rs"]
mod support;
use reference::{Disclosure, Projection, Subject, evaluate, explain, verify};
use std::{hint::black_box, time::Instant};
use support::{LATER, World};

struct Viewer(bool);
impl Disclosure for Viewer {
    fn projection(&self) -> Projection {
        if self.0 {
            Projection::Verdict
        } else {
            Projection::Restricted
        }
    }
}

fn median(iterations: u128, mut sample: impl FnMut()) -> u128 {
    let mut runs = [0; 11];
    for value in &mut runs {
        let start = Instant::now();
        for _ in 0..iterations {
            sample();
        }
        *value = start.elapsed().as_nanos().saturating_mul(1000) / iterations;
    }
    runs.sort_unstable();
    runs[5]
}

fn main() -> Result<(), reference::EvaluationError> {
    let historic = World::base();
    let receipt = evaluate(&historic.input()?)?;
    let mut revised = historic.clone();
    revised.ctx.cut = LATER;
    revised.withdraw(Subject::Link(3));
    let mut alternative = World::two();
    alternative.withdraw(Subject::Link(3));
    let mut large = World::base();
    for n in 1..32 {
        let mut edges = large.rights.iter().copied().skip(1);
        let mut parent = edges.next().ok_or(reference::EvaluationError::Malformed)?;
        let mut leaf = edges.next().ok_or(reference::EvaluationError::Malformed)?;
        parent.id = 2 * n + 2;
        parent.holder = n + 10;
        leaf.id = parent.id + 1;
        leaf.issuer = parent.holder;
        leaf.parent = Some(parent.id);
        large.rights.extend([parent, leaf]);
    }
    let mut exhausted = large.clone();
    exhausted.ctx.fuel = 66;
    println!(
        "Original receipt matches its historical input: {}",
        verify(&historic.input()?, receipt.canonical())?
    );
    println!(
        "World | judgment | semantic units | bytes | evaluation ns | replay ns | restricted ps | verdict ps"
    );
    for (label, w) in [
        ("Root", World::root()),
        ("Base", historic),
        ("Withdrawal", revised),
        ("Alternative", alternative),
        ("Fanout", large),
        ("Exhausted", exhausted),
    ] {
        let input = w.input()?;
        let result = evaluate(&input)?;
        let eval = median(1000, || {
            let _ = black_box(evaluate(black_box(&input)));
        });
        let replay = median(1000, || {
            let _ = black_box(verify(black_box(&input), black_box(result.canonical())));
        });
        let view = median(100_000, || {
            black_box(explain(black_box(Some(&result)), black_box(&Viewer(false))));
        });
        let verdict = median(100_000, || {
            black_box(explain(black_box(Some(&result)), black_box(&Viewer(true))));
        });
        let (eval, replay) = (eval / 1000, replay / 1000);
        println!(
            "{label} | {:?} | {} | {} | {eval} | {replay} | {view} | {verdict}",
            result.judgment(),
            result.spent(),
            result.canonical().len()
        );
    }
    Ok(())
}
