"""[AI] Compare receipt bytes, recheck commitments and isolate restricted output."""

from hashlib import sha256

from compare import Observation, check
from freeze import Trial


def frame(label: bytes, body: bytes) -> bytes:
    return len(label).to_bytes(8) + label + len(body).to_bytes(8) + body


def match(a: Observation, b: Observation) -> None:
    for name, x, y in zip(Observation._fields[:10], a[:10], b[:10], strict=True):
        check(x == y, f"mismatched {name}")
    check(a.restricted == b.restricted == b"WITHHELD".hex(), "disclosure")
    if a.disposition != "evaluate" or a.answer == "E":
        check(a[6:10] == ("-", "-", "-", "-"), "spurious receipt")
        return
    raw = bytes.fromhex(a.receipt)
    check(sha256(raw).hexdigest() == a.digest, "digest")
    label = b"authority/v1/D"
    if raw[8:32] == b"authority/v1/D/exhausted":
        label += b"/exhausted"
    body = raw[16 + len(label) :]
    check(frame(label, body) == raw, "frame")
    check(len(body) >= 32 and body[:32].hex() == a.request, "bound request")
    if label.endswith(b"exhausted"):
        check(
            len(body) == 104
            and a.answer == "U"
            and body[-16:] == (1).to_bytes(8) + (4).to_bytes(8),
            "compact receipt",
        )
        return
    check(
        sha256(frame(b"authority/v1/R", body[32:160])).digest() == body[:32],
        "request commitment",
    )


def replay(
    rows: list[Trial], left: list[Observation], right: list[Observation]
) -> None:
    bases: dict[str, Observation] = {}
    for t, a, b in zip(rows, left, right, strict=True):
        try:
            match(a, b)
        except ValueError as exc:
            raise ValueError(f"{t.key} {t.variant} {exc}") from exc
        if t.variant == "base":
            bases[t.key] = a
        elif t.variant in ("duplicate", "reverse"):
            baseline = bases[t.key]
            # The disposition log follows occurrence order. R and D must not.
            check(
                a[:4] + a[5:11] == baseline[:4] + baseline[5:11], f"{t.key} transport"
            )
    for first, later in (("C27", "C35"), ("C01", "C02"), ("C46", "C47")):
        check(bases[first][:11] == bases[later][:11], f"{first} to {later} replay")
    check(
        bases["C03"].answer == "D" and bases["C04"].answer == "A",
        "independent recovery",
    )
    check(bases["C44"].answer == "A" and bases["C45"].answer == "D", "retention")
