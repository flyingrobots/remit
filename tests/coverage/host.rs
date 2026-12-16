//! [AI] Synthetic D1/E1 host. Only the caller can supply the target and ends.
use super::{
    Basis,
    projection::{base, cut},
};
use reference::{Admission, Boundary, Context, Mode, Permission, Truth, request_id};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};

type Items<'a> = BTreeSet<&'a str>;
type Error = &'static str;
pub(super) struct Observation<'a> {
    pub premises: String,
    pub basis: Option<Basis<'a>>,
    pub diagnostic: Option<char>,
    pub ledger: String,
}

fn bind(
    raw: &str,
    header: &str,
    pins: &BTreeMap<&str, &str>,
    when: u64,
) -> Result<(&'static str, u8), Error> {
    let (name, rest) = raw.split_once('/').ok_or("binding")?;
    let pin = pins.get(name).ok_or("binding")?;
    if rest.ends_with("/back:1") {
        return Err("cycle");
    }
    if rest.contains("/end=") {
        return Err("digest");
    }
    let Some(chain) = rest.strip_suffix("/end") else {
        if name == "u" && rest == "1/-/2/-" && when == 2 {
            return Ok(("u", b'~'));
        }
        return Err("binding");
    };
    let slots: Vec<_> = chain.split('/').collect();
    let (head, tail) = match slots.as_slice() {
        ["1", h] if when == 1 => (*h, "-"),
        ["1", h, "2", t] if when == 2 => (*h, *t),
        _ => return Err("interior"),
    };
    let decoded = match (name, head, tail) {
        ("u", "a1,a2,a3", "-") => ("u", b'1'),
        ("u", "a1,a3", _) => return Err("interior"),
        ("u", "a6", "-") => ("u", b'J'),
        ("u", "-", "-") => ("u", b'0'),
        ("r", "-", "-") => ("r", b'0'),
        ("w", "-", "-") => ("w", b'0'),
        ("w", "-", "x7") => ("w", b'1'),
        ("v", "-", "-") => ("v", b'0'),
        ("v", "-", "a4,a5") => ("v", b'1'),
        ("b", "-", "-") => ("b", b'0'),
        ("b", "-", "k8") => ("b", b'1'),
        ("b", "-", "p9") => ("b", b'p'),
        _ => return Err("body"),
    };
    let hash = Sha256::digest(format!("{header}|{raw}"));
    if format!("{hash:x}") != *pin {
        return Err("fork");
    }
    Ok(decoded)
}

fn office(report: &str, states: [u8; 5], at: u64) -> Result<String, Error> {
    // Office is tested at issue, independently of truth and currency.
    let (role, issued, claim) = match report {
        "report.6.1.u" | "report.8.1.u" => ("office", 1, "u"),
        "report.8.2.u" => ("outside", 2, "u"),
        "report.10.2.u" => ("unknown", 2, "u"),
        "report.6.2.u" => ("office", 2, "u"),
        "report.6.2.uw" => ("office", 2, "uw"),
        "report.6.2.uvw" => ("office", 2, "uvw"),
        "report.6.2.empty" => ("office", 2, "empty"),
        "report.6.2.in" => ("office", 2, "in"),
        "report.7.2.out" => ("office", 2, "out"),
        "report.7.2.other" => ("office", 2, "other"),
        _ => return Err("unknown"),
    };
    let mut result = "true";
    if issued != at {
        result = "prior";
    } else if matches!(claim, "in" | "out" | "other") {
        result = claim;
    } else {
        for (name, observed) in b"urwvb".iter().zip(states) {
            let listed = claim != "empty" && claim.as_bytes().contains(name);
            if matches!(observed, b'?' | b'~') {
                if result == "true" {
                    result = "open";
                }
                if *name == b'v' && listed {
                    result = "missing";
                }
            } else if observed != if listed { b'1' } else { b'0' } {
                result = "false";
                break;
            }
        }
    }
    Ok(format!("{report}={role}.{result}"))
}

fn inspect(
    header: &str,
    pins: &BTreeMap<&str, &str>,
    at: u64,
    items: &Items<'_>,
) -> Result<([u8; 5], String), Error> {
    let mut seen = BTreeMap::new();
    for item in items {
        match *item {
            "root.9" => return Err("root"),
            "copy.a3-other" => return Err("collision"),
            "fresh.1" | "fresh.2" | "expired.2" | "uncertain.10.2" | "accept.base"
            | "reject.base" | "accept.other" | "admission.1.base" | "copy.a1,a2,a3" | "copy.x7"
            | "proof.a4,a5" => (),
            s if s.starts_with("report.") => (),
            s if s.contains('/') => {
                let (k, state) = bind(s, header, pins, at)?;
                if seen.insert(k, state).is_some() {
                    return Err("fork");
                }
            }
            _ => return Err("unknown"),
        }
    }
    let states = ["u", "r", "w", "v", "b"].map(|s| seen.get(s).copied().unwrap_or(b'?'));
    let reports = items
        .iter()
        .filter(|s| s.starts_with("report."))
        .map(|s| office(s, states, at))
        .collect::<Result<Vec<_>, _>>()?;
    Ok((
        states,
        if reports.is_empty() {
            "-".to_owned()
        } else {
            reports.join(",")
        },
    ))
}

fn context(
    profile: &str,
    law: &str,
    request: &str,
    when: u64,
    items: &Items<'_>,
) -> Result<Context, Error> {
    let mut ctx = base(profile);
    ctx.cut = cut(when);
    ctx.policy.law = Sha256::digest(format!("d1.e1.{law}")).into();
    ctx.fresh = match (
        items.contains(format!("fresh.{when}").as_str()),
        when == 2 && items.contains("expired.2"),
    ) {
        (true, false) => Truth::Yes,
        (false, true) => Truth::No,
        (false, false) => Truth::Open,
        (true, true) => return Err("binding"),
    };
    if request == "apply" {
        ctx.request.actor = 4;
        ctx.request.represented = 4;
        ctx.request.permission = Permission::Apply;
        ctx.submission = match (items.contains("accept.base"), items.contains("reject.base")) {
            (true, false) => Truth::Yes,
            (false, true) => Truth::No,
            (false, false) => Truth::Open,
            (true, true) => Truth::Conflict,
        };
    }
    if matches!(law, "retain" | "recheck") {
        ctx.policy.retain = law == "retain";
        ctx.mode = Mode::Retained;
        ctx.boundary = Boundary::Execution;
        if items.contains("admission.1.base") {
            ctx.admission = Some(Admission {
                request: request_id(&ctx.request),
                policy: ctx.policy,
                cut: cut(1),
                decision: [3; 32],
                valid: Truth::Yes,
                boundary: Boundary::Execution,
            });
        }
    }
    Ok(ctx)
}

fn mark(truth: Truth) -> char {
    match truth {
        Truth::Yes => '1',
        Truth::No => '0',
        Truth::Open => '?',
        Truth::Conflict => '!',
    }
}

fn alternative(law: &str, items: &Items<'_>, registered: u8) -> u8 {
    match law {
        "external" => b'?',
        "final" => match (
            items.contains("report.6.2.in") && items.contains("proof.a4,a5"),
            items.contains("report.7.2.out"),
        ) {
            (true, true) => b'!',
            (true, false) => b'1',
            (false, true) => b'0',
            (false, false) => b'?',
        },
        _ => registered,
    }
}

// Relevance under supplement.md. No conflict here can yield a v1 receipt.
fn dispute([u, _, w, _, bar]: [u8; 5], now: Truth) -> char {
    if matches!(bar, b'1' | b'p') || now == Truth::No {
        'D'
    } else if u != b'1' {
        'U'
    } else if w != b'0' {
        'I'
    } else if bar == b'0' && now == Truth::Yes {
        'A'
    } else {
        'U'
    }
}

// The input beside each entry retains its original bytes. Duplicate positions
// are zero-based. Copies cannot supply missing registration.
fn audit(raw: &str, states: [u8; 5], v: u8, law: &str, at: u64) -> String {
    let [u, _, w, _, _] = states;
    let mut first = BTreeMap::new();
    let mut result = Vec::new();
    for (i, item) in raw.split_ascii_whitespace().enumerate() {
        if let Some(index) = first.get(item) {
            result.push(format!("duplicate.{index}"));
            continue;
        }
        first.insert(item, i);
        let reason = match item {
            "u/1/-/2/-" => "unfinished",
            "v/1/-/2/a4,a5/end" if u != b'1' => "missing.parent",
            "w/1/-/2/x7/end" if u != b'1' => "withdrawal.unlinked",
            "copy.a1,a2,a3" if u == b'1' => "matched",
            "copy.x7" if w == b'1' => "matched",
            "proof.a4,a5" if v == b'!' => "disputed",
            "proof.a4,a5" if v == b'1' && u != b'1' => "missing.parent",
            "proof.a4,a5" if law == "final" && v == b'1' => "admitted",
            s if s.starts_with("proof.") || s.starts_with("copy.") => "unconfirmed",
            "accept.other" | "report.7.2.other" => "other",
            "uncertain.10.2" => "office.unknown",
            "fresh.1" if at != 1 => "prior",
            s if s.starts_with("report.") => "testimony",
            _ => "admitted",
        };
        result.push(reason.to_owned());
    }
    result.join(",")
}

pub(super) fn observe<'a>(trust: &str, delivery: &'a str) -> Result<Observation<'a>, Error> {
    if delivery.len() > 65_536 || delivery.split_ascii_whitespace().take(65).count() > 64 {
        return Err("oversize");
    }
    if !trust.is_ascii() || trust.len() > 512 || !delivery.is_ascii() {
        return Err("binding");
    }
    let mut tokens = trust.split(' ');
    let header = tokens.next().ok_or("target")?;
    let parts: Vec<_> = header.split('.').collect();
    let [
        "d1",
        "e1",
        law @ ("registered" | "retain" | "recheck" | "external" | "final"),
        request @ ("base" | "apply"),
        time @ ("1" | "2"),
        "1",
    ] = parts.as_slice()
    else {
        return Err("target");
    };
    let at = if *time == "1" { 1 } else { 2 };
    let mut pins = BTreeMap::new();
    for pin in tokens {
        let (name, digest) = pin.split_once('=').ok_or("binding")?;
        if !matches!(name, "u" | "r" | "w" | "v" | "b")
            || digest.len() != 64
            || !digest.bytes().all(|b| b.is_ascii_hexdigit())
            || pins.insert(name, digest).is_some()
        {
            return Err("binding");
        }
    }
    let items = delivery.split_ascii_whitespace().collect();
    let ctx = context(trust, law, request, at, &items)?;
    let (states, reports) = inspect(header, &pins, at, &items)?;
    let [u, retired, w, reg, b] = states;
    let v = alternative(law, &items, reg);
    let ledger = audit(delivery, states, v, law, at);
    let conflict = v == b'!';
    let diagnostic = conflict.then(|| dispute(states, ctx.fresh));
    let basis = (!conflict).then(|| Basis::project(delivery, ctx, [u, retired, w, v, b]));
    let closed = if let Some(value) = &basis {
        if value.ctx.closed { '1' } else { '0' }
    } else {
        '!'
    };
    let flags: String = [
        closed,
        if u == b'1' && w == b'?' { '?' } else { '1' },
        if b == b'?' { '?' } else { '1' },
        mark(ctx.fresh),
        mark(ctx.submission),
        if ctx.admission.is_some() { '1' } else { '0' },
    ]
    .iter()
    .collect();
    let sources = std::str::from_utf8(&states).map_err(|_| "binding")?;
    let disposition = if conflict { "conflict" } else { "evaluate" };
    let premises = format!("{sources}\t{flags}\t{reports}\t{disposition}");
    Ok(Observation {
        premises,
        basis,
        diagnostic,
        ledger,
    })
}
