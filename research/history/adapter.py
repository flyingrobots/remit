"""One offline D1 observation from owner inputs and selected writer bundles."""

from pathlib import Path
from tempfile import TemporaryDirectory

from bridge import bind, observe
from host import ORDER, Target, require
from saved import batch, stage


def project(
    lab: Path,
    target: Target,
    owner: str,
    statements: tuple[str, ...],
    delivery: dict[str, Path],
) -> tuple[str, str]:
    """Return the existing observer input plus private gaps in canonical source order.

    The caller supplies an installed reader, independent target and owner pins.
    No owner record or cached result is consulted from a delivery directory.
    Only the controlled D1 fixture vocabulary and local bundles are supported.
    """
    require(bool(owner) and owner.partition(" ")[0] == target.header, "target mismatch")
    require(set(delivery) <= set(ORDER), "unrecognized writer")
    if not delivery:
        return bind(owner, {}, statements), ORDER
    names = [k for k in ORDER if k in delivery]
    with TemporaryDirectory() as scratch:
        root = Path(scratch)
        for name in names:
            stage(root / name, target, {name: delivery[name]})
        stage(root / "lane", target, delivery)
        lane, *writers = batch(lab, [root / "lane", *(root / name for name in names)])
        return observe(
            target, owner, statements, lane, dict(zip(names, writers, strict=True))
        )
