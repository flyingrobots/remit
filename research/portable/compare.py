"""Compare retained transcripts. This instrument never executes either consumer."""

from collections import Counter
from hashlib import sha256
from pathlib import Path
from sys import argv

BASE = Path(__file__).resolve().parent
Table = dict[str, list[str]]


def require(ok: bool, message: str) -> None:
    if not ok:
        raise ValueError(message)


def table(path: Path) -> Table:
    data: Table = {}
    with path.open(encoding="ascii") as source:
        for _ in range(1025):
            row = source.readline(16385)
            if not row:
                return data
            key, *values = row.rstrip("\n").split("\t")
            require(
                len(row) <= 16384 and key not in data and bool(values),
                f"malformed row {key}",
            )
            data[key] = values
    raise ValueError("oversized table")


def compare(folder: Path, profile: str) -> Table:
    first = table(folder / f"p{profile}")
    second = table(folder / f"r{profile}")
    require(first.keys() == second.keys(), "different questions")
    columns = [
        "normalization",
        "verdict",
        "derivation",
        "R",
        "D",
        "bytes",
        "restricted",
        "privileged",
        "testimony",
    ]
    for name, row in first.items():
        if row == ["Invalid"]:
            require(
                name == "opposed-inventory" and second[name] == row, "invalid status"
            )
            continue
        for title, left, right in zip(columns, row, second[name], strict=True):
            require(left == right, f"{name} disagreement in {title}")
        require(row[6] == "WITHHELD" and row[7] == row[1], f"projection {name}")
        require(sha256(bytes.fromhex(row[5])).hexdigest() == row[4], f"digest {name}")
    print(f"Profile {profile} matched {len(first)} questions")
    return first


def verdict(row: list[str]) -> str:
    return row[0] if len(row) == 1 else row[1]


def audit(folder: Path) -> None:
    full = compare(folder, "2")
    reduced = compare(folder, "9")
    retry = compare(folder, "j")
    named = table(BASE / "predictions.tsv")
    finite = table(BASE / "finite.tsv")
    require(
        len(named) == 61
        and len(finite) == 512
        and full.keys() == named.keys() | finite.keys(),
        "coverage",
    )
    require(
        reduced.keys() == full.keys() and reduced["base"][1] == "Underdetermined",
        "anchors",
    )
    require(
        retry.keys() == {"jim", "wrong-submission", "bad-submission"}, "retry coverage"
    )
    for name in retry:
        require(verdict(retry[name]) == named[name][0], name)
    for name, expected in finite.items():
        require(verdict(full[name]) == expected[0], f"oracle {name}")
    print("Oracle", Counter(verdict(full[name]) for name in finite))
    delta = {
        name: verdict(full[name])
        for name, prediction in named.items()
        if verdict(full[name]) != prediction[0]
    }
    print("Frozen differences", delta)
    require(
        delta
        == {
            "later-minus-inventory.2.123": "Underdetermined",
            "jim": "Denied",
            "bad-submission": "Denied",
            "wrong-submission": "Denied",
        },
        "unexpected prediction difference",
    )
    for name in ("base", "root"):
        retained = (
            (BASE.parent / "tests" / f"{name}.hex")
            .read_text(encoding="ascii")
            .splitlines()
        )
        require(retained == full[name][3:6], f"golden {name}")
    require(
        full["irrelevant"][0].rsplit("/", 1)[0] == full["base"][0].rsplit("/", 1)[0]
        and full["irrelevant"][1] == full["base"][1] == "Authorized"
        and full["irrelevant"][2] == "8/1/123/12,22,31"
        and full["base"][2] == "7/1/123/12,22,31"
        and full["irrelevant"][4] != full["base"][4],
        "support",
    )
    require(full["ordered"] == full["base"], "order")
    for name, mask in [
        ("legitimate", "1111"),
        ("no-office", "1100"),
        ("wrong", "1011"),
        ("no-reliance", "1110"),
    ]:
        require(
            full[name][-1] == mask and full[name][4] == full["base"][4],
            f"jurisdiction {name}",
        )
    print("Matched goldens, scoped reports, support and declared discrepancies")
    for name, row in full.items():
        if "-minus-" in name:
            print(name, row[0], row[1], row[2], sep="\t")


if __name__ == "__main__":
    audit(Path(argv[1]))
