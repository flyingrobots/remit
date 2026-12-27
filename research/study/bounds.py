"""[AI] Verify limits independently of either reader's measured cost."""

from hashlib import sha256
from pathlib import Path

from compare import Observation, check
from domain import Packet
from freeze import Trial
from isolate import paired
from replay import match


def counts(t: Trial) -> tuple[int, int]:
    initial, _, w, v, bar = t.prediction().sources
    rights = {"1": 3, "J": 1}.get(initial, 0)
    if initial == "1" and (
        v == "1" or {"report.6.2.in", "proof.a4,a5"} <= set(t.packet.delivery)
    ):
        rights += 2
    return rights + int(w == "1") + int(bar in "1p"), rights


def charge(t: Trial) -> int:
    indexed, visits = counts(t)
    return indexed + visits + 1


def ingress(p: Packet) -> list[str]:
    text = " ".join(p.delivery)
    return [
        text.ljust(65536),
        text.ljust(65537),
        *(
            " ".join((*p.delivery, *([p.delivery[0]] * (n - len(p.delivery)))))
            for n in (64, 65)
        ),
    ]


def u(n: int) -> bytes:
    return n.to_bytes(8)


def inspect(t: Trial, obs: Observation, left: int) -> bytes:
    """Locate the trace using predicted fact sizes independent of the receipt."""
    data = bytes.fromhex(obs.receipt)
    payload = data[30:]
    indexed, visits = counts(t)
    # Request, policy, cut, mode, boundary, profile and six obligation words.
    limits = 344 + 168 * int(obs.flags[-1] == "1")
    check(payload[264:296] == sha256(t.packet.trust.encode()).digest(), "trust profile")
    check(
        payload[limits : limits + 32] == u(left) + u(131072) + u(1) + u(indexed),
        "limits and count",
    )
    size = 152 * visits + 8 * max(0, visits - 1) + 104 * (indexed - visits)
    trace = payload[limits + 32 + size :]
    interrupted = left < charge(t)
    check(obs.answer == ("U" if interrupted else t.prediction().verdict), "resolution")
    check(int(obs.units) == min(left, charge(t)), "exhaustive cost")
    expected = [
        "-ADUI".index(obs.answer),
        indexed,
        int(obs.units),
        2 if visits >= 3 else 0,
        int(t.prediction().verdict != "U"),
    ]
    prefix = b"".join(map(u, expected)) + (u(1) + u(3) if interrupted else u(0))
    check(trace.startswith(prefix), "judgment, depth, sufficiency or pending step")
    offset = len(prefix)
    check(
        trace[offset : offset + 8] == u(1)
        and trace[offset + 16 : offset + 24] == u(visits),
        "global or visits",
    )
    return data


def probes(
    binary: Path, folder: Path, rows: list[Trial], base: list[Observation]
) -> int:
    selected = [
        (t, a) for t, a in zip(rows, base, strict=True) if a.disposition == "evaluate"
    ]
    runs: list[str] = []
    for t, a in selected:
        inspect(t, a, 4096)
        cost = charge(t)
        runs.extend(
            f"{t.packet.line()}\t{fuel}\t{limit}"
            for fuel, limit in (
                (cost, 131072),
                (cost - 1, 131072),
                (4096, 144),
                (4096, 143),
            )
        )
    sample, normal = next(
        (t, a) for t, a in selected if t.key == "C06" and t.variant == "base"
    )
    runs.extend(
        f"{sample.packet.trust}\t{raw}\t4096\t131072" for raw in ingress(sample.packet)
    )
    left, right = paired(binary, folder, runs)
    for i, (x, y) in enumerate(zip(left, right, strict=True)):
        match(x, y)
        if i >= len(selected) * 4:
            if i % 2:
                check(x.disposition == "oversize" and x.answer == "X", "ingress bypass")
            else:
                check(x.receipt == normal.receipt, "neutral delivery")
            continue
        t, a = selected[i // 4]
        check(x[:5] == a[:5], f"{t.key} changed premises")
        if i % 4 < 2:
            inspect(t, x, charge(t) - i % 4)
        elif i % 4 == 2:
            # Reconstruct the committed transcript under the smaller output cap.
            full = bytearray.fromhex(a.receipt)
            pos = 30 + 344 + 168 * int(a.flags[-1] == "1") + 8
            full[pos : pos + 8] = u(144)
            compact = bytes.fromhex(x.receipt)
            check(compact[72:104] == sha256(full).digest(), "compact commitment")
            check(
                x.units == a.units and x.request == a.request, "output changed charges"
            )
        else:
            check(x.answer == "E" and x.receipt == "-", "no receipt fits")
    return len(runs)
