//! [AI] Private offline observation driver for the Rust test host.
use super::host;
use reference::{
    DecisionReceipt, Disclosure, EvaluationError, EvaluationV1, Judgment, Projection, evaluate,
    explain, request_id, verify,
};
use std::{
    fmt::Write as _,
    io::{BufRead, Write},
    time::Instant,
};

struct Restricted;
impl Disclosure for Restricted {
    fn projection(&self) -> Projection {
        Projection::Restricted
    }
}

fn hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        write!(out, "{byte:02x}").unwrap();
    }
    out
}

fn fields(r: &DecisionReceipt, request: &[u8]) -> String {
    let verdict = match r.judgment() {
        Judgment::Authorized => 'A',
        Judgment::Denied => 'D',
        Judgment::Underdetermined => 'U',
        Judgment::Inconsistent => 'I',
    };
    format!(
        "{verdict}\t{}\t{}\t{}\t{}",
        r.spent(),
        hex(request),
        hex(&r.identity()),
        hex(r.canonical())
    )
}

pub(super) fn line(trust: &str, delivery: &str, fuel: u64, output: u64) -> String {
    let start = Instant::now();
    let obs = host::observe(trust, delivery);
    let elapsed = start.elapsed().as_nanos();
    let no = hex(explain(None, &Restricted));
    let result = match obs {
        Err(reason) => format!("-\t-\t-\t{reason}\trejected\tX\t-\t-\t-\t-\t{no}"),
        Ok(record) => {
            let prefix = format!("{}\t{}", record.premises, record.ledger);
            if let Some(mut basis) = record.basis {
                basis.ctx.fuel = fuel;
                basis.ctx.output = output;
                let request = request_id(&basis.ctx.request);
                let input = EvaluationV1::load(&basis, delivery.as_bytes()).unwrap();
                match evaluate(&input) {
                    Err(EvaluationError::EvaluatorFailure) => {
                        format!("{prefix}\tE\t-\t-\t-\t-\t{no}")
                    }
                    receipt => {
                        let receipt = receipt.unwrap();
                        let value = fields(&receipt, &request);
                        let restricted = hex(explain(Some(&receipt), &Restricted));
                        assert!(verify(&input, receipt.canonical()).unwrap());
                        assert!(!verify(&input, &request).unwrap());
                        format!("{prefix}\t{value}\t{restricted}")
                    }
                }
            } else {
                let diagnostic = record.diagnostic.unwrap();
                format!("{prefix}\t{diagnostic}\t-\t-\t-\t-\t{no}")
            }
        }
    };
    format!("{result}\t{elapsed}\t{}", start.elapsed().as_nanos())
}

// Only an explicit invocation in a private scratch directory reads the stream.
// The test executable receives four observer fields, no names or predictions.
#[test]
fn offline_observations() {
    if std::env::var_os("REMIT_STUDY_BATCH").is_none() {
        return;
    }
    let out = std::fs::File::create_new("rust.tsv").unwrap();
    let mut writer = std::io::BufWriter::new(out);
    for row in std::io::stdin().lock().lines() {
        let row = row.unwrap();
        let parts: Vec<_> = row.split('\t').collect();
        let [trust, delivery, fuel, output] = <&[&str; 4]>::try_from(parts.as_slice()).unwrap();
        let result = line(
            trust,
            delivery,
            fuel.parse().unwrap(),
            output.parse().unwrap(),
        );
        writeln!(writer, "{result}").unwrap();
    }
    writer.flush().unwrap();
}
