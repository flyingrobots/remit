"""Optional host bridge from checked Git Warp observations to D1 observer inputs."""

from hashlib import sha256

from host import ORDER, Inventory, Target, recover, require


def compare_union(lane: Inventory, selected: dict[str, Inventory]) -> str:
    expected = tuple(sorted(e for stream in selected.values() for e in stream.entries))
    require(lane.entries == expected, "inventory disagrees with isolated writers")
    return "".join(name for name in ORDER if name not in selected)


def bind(owner: str, ranges: dict[str, str], statements: tuple[str, ...]) -> str:
    header, *pins = owner.split()
    trusted = [header]
    require(
        all("/" not in s and not any(c.isspace() for c in s) for s in statements),
        "non-register statement",
    )
    delivery = list(statements)
    for k in ORDER:
        if k not in ranges:
            continue
        body = ranges[k]
        digest = sha256((header + "|" + body).encode("ascii")).hexdigest()
        pin = k + "=" + digest
        require(
            pin in pins and body.startswith(k + "/"),
            "body is outside the selected register",
        )
        trusted.append(pin)
        delivery.append(body)
    return " ".join(trusted) + "\t" + " ".join(delivery)


def observe(
    target: Target,
    owner: str,
    statements: tuple[str, ...],
    lane: Inventory,
    selected: dict[str, Inventory],
) -> tuple[str, str]:
    require(target.header == owner.split()[0], "joint cut mismatch")
    gaps = compare_union(lane, selected)
    registers = recover(target, selected)
    return bind(owner, registers, statements), gaps
