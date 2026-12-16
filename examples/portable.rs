//! Fixture-only Rust host. Operates on independently pinned mktxt packets.
#![forbid(unsafe_code)]
use reference::{
    Admission, Allocation, Boundary, Context, Cut, Disclosure, EvaluationError, EvaluationV1, Fact,
    Judgment, Materials, Mode, Permission, Policy, Projection, Request, Scope, Subject, Truth,
    Verifier, Withdrawal, evaluate, explain, request_id, verify,
};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeSet, env, error::Error, fmt::Write as _, fs::File, hint::black_box, io::Read,
    path::Path, time::Instant,
};

type Failure = Box<dyn Error>;
type Records<'a> = BTreeSet<&'a str>;

fn hex(bytes: &[u8]) -> String {
    let mut result = String::new();
    for byte in bytes {
        let _ = write!(result, "{byte:02x}");
    }
    result
}
fn read(dir: &Path, name: &str) -> Result<String, Failure> {
    let mut text = String::new();
    File::open(dir.join(name))?
        .take(131_073)
        .read_to_string(&mut text)?;
    if text.len() > 131_072 || !text.is_ascii() {
        return Err("invalid file".into());
    }
    Ok(text)
}
fn open_packet(dir: &Path) -> Result<(String, String), Failure> {
    let pins = read(dir, "anchors.txt")?;
    let mut hashes = pins
        .lines()
        .filter_map(|line| line.split_whitespace().next());
    let packet = read(dir, "historical.mktctx")?;
    let registry = read(dir, "registry.txt")?;
    let check = |text: &str, expected: Option<&str>| -> Result<(), Failure> {
        if Some(hex(&Sha256::digest(text)).as_str()) != expected {
            return Err("untrusted material".into());
        }
        Ok(())
    };
    check(&packet, hashes.next())?;
    check(&registry, hashes.next())?;
    if !packet.starts_with("MKTCTX/5\n") {
        return Err("wrong transport".into());
    }
    let mut payload = String::new();
    let mut remaining = packet.as_str();
    while let Some((_, chunk)) = remaining.split_once("\n@chunk ") {
        let (header, rest) = chunk.split_once('\n').ok_or("missing content")?;
        let size = header
            .split_whitespace()
            .find_map(|s| s.strip_prefix("bytes="))
            .ok_or("missing length")?
            .parse()?;
        let (data, next) = rest.split_at_checked(size).ok_or("short chunk")?;
        payload.push_str(data);
        remaining = next;
    }
    check(&payload, hashes.next())?;
    Ok((payload, registry))
}

fn truth(pos: bool, neg: bool) -> Truth {
    match (pos, neg) {
        (true, true) => Truth::Conflict,
        (true, false) => Truth::Yes,
        (false, true) => Truth::No,
        _ => Truth::Open,
    }
}
fn digit(t: Truth) -> char {
    match t {
        Truth::Yes => '1',
        Truth::No => '2',
        Truth::Open => '3',
        Truth::Conflict => '4',
    }
}
fn cut(t: u64) -> Cut {
    Cut {
        authority: t,
        application: 1,
    }
}

fn context(question: &str, profile: u8, set: &Records<'_>) -> Result<Context, Failure> {
    let words = question.split_whitespace().collect::<Vec<_>>();
    let &[template, lane, fuel, cap] = words.as_slice() else {
        return Err("bad question".into());
    };
    let (actor, represented, permission) = match template {
        "root" => (1, 1, Permission::Submit),
        "base" | "retain" | "recheck" => (3, 1, Permission::Submit),
        "jim" => (4, 4, Permission::Apply),
        _ => return Err("unsupported operation".into()),
    };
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
        actor,
        represented,
        permission,
        scope,
        payload: None,
        subject: [0; 32],
    };
    let policy = Policy {
        law: [1; 32],
        epoch: 1,
        owner: 1,
        forbidden: 0,
        retain: template == "retain",
        fuel: 4096,
    };
    let continuation = matches!(template, "retain" | "recheck");
    let admission = set.contains("admitted.1.base").then(|| Admission {
        request: request_id(&request),
        policy,
        cut: cut(1),
        decision: [3; 32],
        valid: Truth::Yes,
        boundary: Boundary::Execution,
    });
    let has = |s: String| set.contains(s.as_str());
    let fresh = truth(has(format!("fresh.{lane}")), has(format!("expired.{lane}")));
    let submission = if permission == Permission::Apply {
        truth(
            has(format!("accepted.{lane}.base")),
            has(format!("rejected.{lane}.base")),
        )
    } else {
        Truth::Yes
    };
    let delivered = set.iter().any(|x| x.starts_with("withdraw.8."));
    let clearance = if profile == 2 {
        truth(
            has(format!("clear.{lane}.0")) || (delivered && has(format!("clear.{lane}.8"))),
            has(format!("ban.{lane}")),
        )
    } else {
        Truth::Open
    };
    Ok(Context {
        request,
        policy,
        cut: cut(lane.parse()?),
        mode: if continuation {
            Mode::Retained
        } else {
            Mode::New
        },
        boundary: if continuation {
            Boundary::Execution
        } else {
            Boundary::Admission
        },
        profile: [profile; 32],
        closed: false,
        clearance,
        fresh,
        submission,
        observation: None,
        admission,
        fuel: fuel.parse()?,
        output: cap.parse()?,
        accounting: 1,
    })
}

struct Adapter {
    ctx: Context,
    facts: Vec<Fact>,
    line: String,
    summary: String,
}
impl Verifier for Adapter {
    fn authenticate(&self, source: &[u8]) -> Result<Materials, EvaluationError> {
        if self.line.as_bytes() != source {
            return Err(EvaluationError::InvalidWitness);
        }
        Ok(Materials {
            context: self.ctx,
            facts: self.facts.clone(),
        })
    }
}

fn allocation(
    ctx: &Context,
    set: &Records<'_>,
    key: &str,
    parent: &str,
    issuer: &str,
    holder: &str,
) -> Result<Allocation, Failure> {
    let lane = ctx.cut.authority;
    let id = key.parse()?;
    let (exercise, transfer, depth) = match id {
        1 => (10, 10, 4),
        2 | 4 => (10, 10, 3),
        3 | 5 => (2, 0, 2),
        6 => (4, 0, 4),
        _ => return Err("allocation".into()),
    };
    let standing = if matches!(id, 3 | 5) {
        truth(
            set.contains(format!("live.{id}.{lane}").as_str()),
            set.contains(format!("dead.{id}.{lane}").as_str()),
        )
    } else {
        Truth::Yes
    };
    let p = parent.parse()?;
    Ok(Allocation {
        id,
        parent: (p != 0).then_some(p),
        issuer: issuer.parse()?,
        holder: holder.parse()?,
        exercise,
        transfer,
        depth,
        until: Cut {
            authority: 99,
            application: 99,
        },
        scope: ctx.request.scope,
        standing,
    })
}
fn reconstruct(row: &str, registry: &Records<'_>, profile: u8) -> Result<Option<Adapter>, Failure> {
    let mut fields = row.split('\t');
    let _ = fields.next();
    let q = fields.next().ok_or("question")?;
    let delivered = fields
        .next()
        .ok_or("records")?
        .split(' ')
        .collect::<Vec<_>>();
    if row.len() > 4096 || delivered.len() > 64 || fields.next().is_some() {
        return Err("length".into());
    }
    let set = delivered.into_iter().collect::<Records<'_>>();
    if !set.is_subset(registry) {
        return Err("unregistered evidence".into());
    }
    let mut ctx = context(q, profile, &set)?;
    let lane = ctx.cut.authority;
    let mut inventory = None;
    let mut ids = String::new();
    let mut facts = Vec::new();
    let mut links = Vec::new();
    let mut event = "-".to_owned();
    let other = set.contains("other.7.1");
    for token in &set {
        let args = token.split('.').collect::<Vec<_>>();
        match args.as_slice() {
            ["right", key, parent, issuer, holder] => {
                let a = allocation(&ctx, &set, key, parent, issuer, holder)?;
                let standing = a.standing;
                facts.push(Fact::Right(a));
                links.push(format!("{key}{}", digit(standing)));
                ids.push_str(key);
            }
            ["inventory", t, listed] if t.parse::<u64>()? == lane => {
                if inventory.replace(*listed).is_some() {
                    return Ok(None);
                }
            }
            ["withdraw", key, by, link, issued] => {
                let office = if *by == "1" || set.contains(format!("office.{by}.{issued}").as_str())
                {
                    Truth::Yes
                } else {
                    Truth::Open
                };
                let time = cut(issued.parse()?);
                facts.push(Fact::Withdraw(Withdrawal {
                    id: key.parse()?,
                    by: by.parse()?,
                    subject: Subject::Link(link.parse()?),
                    resources: 1,
                    issued: time,
                    effective: time,
                    lost: None,
                    jurisdiction: office,
                    standing: Truth::Yes,
                }));
                event = format!("{by}{link}{issued}{}", digit(office));
            }
            ["other", "7", "1"] => facts.push(Fact::Withdraw(Withdrawal {
                id: 9,
                by: 1,
                subject: Subject::Principal(7),
                resources: 1,
                issued: cut(1),
                effective: cut(1),
                lost: None,
                jurisdiction: Truth::Yes,
                standing: Truth::Yes,
            })),
            _ => {}
        }
    }
    ctx.closed = inventory == Some(ids.as_str());
    let summary = format!(
        "{q}/{profile}/{}{}{}{}{}/{}/{event}/{}",
        u8::from(ctx.closed),
        digit(ctx.clearance),
        digit(ctx.fresh),
        digit(ctx.submission),
        u8::from(ctx.admission.is_some()),
        links.join(","),
        u8::from(other)
    );
    Ok(Some(Adapter {
        ctx,
        facts,
        line: row.to_owned(),
        summary,
    }))
}
struct View(bool);
impl Disclosure for View {
    fn projection(&self) -> Projection {
        if self.0 {
            Projection::Verdict
        } else {
            Projection::Restricted
        }
    }
}
fn report(line: &str, judgment: Judgment) -> String {
    let Some((_, text)) = line.split_once("report.") else {
        return "-".to_owned();
    };
    let Some((issuer, value)) = text
        .split_whitespace()
        .next()
        .and_then(|s| s.split_once(".base."))
    else {
        return "-".to_owned();
    };
    let correct = matches!(
        (value, judgment),
        ("1", Judgment::Authorized) | ("2", Judgment::Denied)
    );
    format!(
        "1{}{}{}",
        u8::from(correct),
        u8::from(matches!(issuer, "6" | "8")),
        u8::from(issuer == "6")
    )
}

fn emit(line: &str, name: &str, host: &Adapter) -> Result<(), Failure> {
    let input = EvaluationV1::load(host, line.as_bytes()).map_err(|_| "invalid snapshot")?;
    let r = evaluate(&input).map_err(|_| "evaluation")?;
    let path = r.path().iter().map(u64::to_string).collect::<String>();
    let visits = r
        .visits()
        .iter()
        .map(|(id, t)| format!("{id}{}", digit(*t)))
        .collect::<Vec<_>>()
        .join(",");
    let restricted = std::str::from_utf8(explain(Some(&r), &View(false)))?;
    let verdict = std::str::from_utf8(explain(Some(&r), &View(true)))?;
    println!(
        "{name}\t{}\t{verdict}\t{}/{}/{path}/{visits}\t{}\t{}\t{}\t{restricted}\t{verdict}\t{}",
        host.summary,
        r.spent(),
        u8::from(r.sufficient()),
        hex(&request_id(&host.ctx.request)),
        hex(&r.identity()),
        hex(r.canonical()),
        report(line, r.judgment())
    );
    Ok(())
}

fn measure(payload: &str, registry: &Records<'_>) -> Result<(), Failure> {
    const WORLDS: u16 = 512;
    let worlds = || payload.lines().filter(|s| s.starts_with("world-"));
    if worlds().count() != usize::from(WORLDS) {
        return Err("measure requires 512 benchmark worlds".into());
    }
    let mut costs = [[0_u128; 11]; 3];
    for i in 0..11 {
        let start = Instant::now();
        let mut inputs = Vec::new();
        for line in worlds() {
            let host = reconstruct(line, registry, 2)?.ok_or("invalid")?;
            inputs.push(EvaluationV1::load(&host, line.as_bytes()).map_err(|_| "load")?);
        }
        let normalized = Instant::now();
        let output = inputs
            .iter()
            .map(evaluate)
            .collect::<Result<Vec<_>, _>>()
            .map_err(|_| "evaluation")?;
        let evaluated = Instant::now();
        for (r, input) in output.iter().zip(&inputs) {
            if !black_box(verify(input, r.canonical()).map_err(|_| "verify")?) {
                return Err("difference".into());
            }
        }
        let end = Instant::now();
        for (column, duration) in
            costs
                .iter_mut()
                .zip([normalized - start, evaluated - normalized, end - evaluated])
        {
            *column.get_mut(i).ok_or("batch")? = duration.as_nanos() / u128::from(WORLDS);
        }
    }
    for mut series in costs {
        series.sort_unstable();
        println!("{} ns", series.get(5).ok_or("median")?);
    }
    Ok(())
}
fn main() -> Result<(), Failure> {
    let folder = env::args().nth(1).ok_or("packet directory")?;
    let choice = env::args().nth(2).ok_or("profile")?;
    let (payload, roster) = open_packet(Path::new(&folder))?;
    let registry = roster.lines().collect::<Records<'_>>();
    if choice == "measure" {
        return measure(&payload, &registry);
    }
    let profile = choice.parse()?;
    if !matches!(profile, 2 | 9) {
        return Err("unknown trust profile".into());
    }
    let mut names = BTreeSet::new();
    for line in payload.lines() {
        let name = line.split_once('\t').ok_or("name")?.0;
        if !names.insert(name) {
            return Err("duplicate".into());
        }
        if let Some(host) = reconstruct(line, &registry, profile)? {
            emit(line, name, &host)?;
        } else {
            println!("{name}\tInvalid");
        }
    }
    Ok(())
}
