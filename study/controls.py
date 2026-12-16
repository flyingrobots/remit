"""[AI] Named trial construction. Each row fixes exactly one owner history."""

from dataclasses import dataclass, replace

from domain import CLEAN, History, Packet

WITHDRAWN = ("report.6.2.uw", "copy.a1,a2,a3", "copy.x7")
OLD = "report.6.1.u"
FINAL = ("report.6.2.in", "report.7.2.out", "proof.a4,a5")


@dataclass(frozen=True, slots=True)
class Case:
    original: History
    packet: Packet
    expected: str
    change: str


def case(
    original: History,
    answer: str,
    change: str,
    delivery: tuple[str, ...] = CLEAN,
    *,
    reveal: str = "wvb",
) -> Case:
    return Case(original, original.view(reveal, delivery=delivery), answer, change)


def drop(c: Case, *names: str) -> Case:
    p = c.packet
    for name in names:
        i = next(
            i for i, token in enumerate(p.delivery) if token.startswith(name + "/")
        )
        p = p.without(i)
    return replace(c, packet=p)


def alter(c: Case, source: str, replacement: str) -> Case:
    p = c.packet
    items = tuple(replacement if x.split("/")[0] == source else x for x in p.delivery)
    if items == p.delivery:
        raise ValueError("mutation had no target")
    return replace(c, packet=p.with_delivery(items))


def coverage() -> list[Case]:
    only = History(4)
    both = History(6)
    clean = History(0)
    empty = History(0, initial="-")
    summary = ("report.6.2.empty",)
    return [
        drop(
            case(only, "U", "withdrawn report only", WITHDRAWN), "u", "r", "w", "v", "b"
        ),
        drop(
            case(both, "U", "hidden V report only", WITHDRAWN), "u", "r", "w", "v", "b"
        ),
        case(only, "D", "withdrawn replay", WITHDRAWN),
        case(both, "A", "recover V", WITHDRAWN),
        case(only, "D", "no summary", WITHDRAWN[1:]),
        case(clean, "A", "clean replay"),
        case(History(1), "U", "hide bar", reveal="wv"),
        case(History(1), "D", "recover bar"),
        case(only, "U", "hide withdrawal", reveal="vb"),
        case(only, "D", "recover withdrawal"),
        case(both, "A", "only U withdrawn"),
        case(History(3), "D", "capability withdrawal"),
        case(History(3, bar="p9"), "D", "principal withdrawal"),
        case(empty, "D", "zero allocations", summary),
        drop(case(empty, "U", "missing initial register", summary), "u"),
        alter(case(empty, "U", "interrupted range", summary), "u", "u/1/-/2/-"),
        alter(
            case(empty, "X", "false digest", summary), "u", "u/1/-/2/-/end=" + "0" * 64
        ),
        drop(case(only, "U", "retired writer missing", WITHDRAWN), "r"),
        alter(case(clean, "X", "interior omission"), "u", "u/1/a1,a3/2/-/end"),
        drop(case(both, "U", "listed V unavailable", ("report.6.2.uvw",)), "v"),
        drop(case(History(2), "U", "V without parent"), "u"),
        alter(case(clean, "X", "same-height fork"), "v", "v/1/-/2/a4,a5/end"),
        alter(case(clean, "X", "cycle"), "u", "u/1/a1,a2,a3/2/-/back:1"),
        alter(
            case(clean, "X", "same-count substitution"),
            "u",
            "u/1/a1,a2,a3-other/2/-/end",
        ),
        case(clean, "X", "colliding bodies", (*CLEAN, "copy.a3-other")),
        case(clean, "A", "repeat occurrence", (*CLEAN, CLEAN[1])),
    ]


def authority() -> list[Case]:
    clean = History(0)
    absent = History(4)
    jim = History(0, request="apply", initial="a6")
    old = (OLD, CLEAN[1])

    def final(
        world: int, result: str, why: str, reports: tuple[str, ...] = FINAL
    ) -> Case:
        return case(History(world, law="final"), result, why, reports, reveal="wb")

    return [
        case(History(0, cut=1), "A", "at appointment", old),
        case(absent, "D", "competent false report"),
        case(clean, "A", "at exclusive end", ("report.8.2.u",)),
        alter(
            case(clean, "U", "unknown office", ("report.10.2.u",)),
            "fresh.2",
            "uncertain.10.2",
        ),
        case(clean, "A", "later loss", ("report.8.1.u",)),
        case(clean, "X", "self appointment", (*CLEAN, "root.9")),
        drop(case(clean, "U", "old list alone", old), "u", "r", "w", "v", "b"),
        drop(case(clean, "U", "both lists", (*old, CLEAN[0])), "u", "r", "w", "v", "b"),
        case(History(0, cut=1), "A", "replay earlier cut", old),
        alter(case(clean, "D", "expiry"), "fresh.2", "expired.2"),
        final(6, "I", "decisive dispute"),
        final(2, "A", "independent U"),
        final(3, "D", "undisputed veto"),
        final(6, "A", "other subject", (FINAL[0], "report.7.2.other", FINAL[2])),
        case(jim, "U", "wrong application subject", ("accept.other",)),
        case(jim, "A", "matching application subject", ("accept.base",)),
        case(jim, "I", "opposed acceptance", ("accept.base", "reject.base")),
        case(
            History(4, law="retain"), "A", "retained admission", ("admission.1.base",)
        ),
        case(
            History(4, law="recheck"), "D", "mandatory recheck", ("admission.1.base",)
        ),
        case(
            absent,
            "D",
            "producer discarded proposal a4,a5 before registration",
            WITHDRAWN,
        ),
        case(absent, "D", "V never attempted", WITHDRAWN),
        case(History(4, law="external"), "U", "outside V can take effect", WITHDRAWN),
    ]


def controls() -> dict[int, Case]:
    return dict(enumerate(coverage() + authority(), 1))
