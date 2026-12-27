/** D1 fixture I/O through the pinned public Git Warp entry points. */
import {
  GitStorage,
  RetainedWriteReceipt,
  Runtime,
  Warp,
  WarpAccessPort,
  WarpAddress,
  WarpWriteGrant,
  type WarpWriteRequest,
} from "../dist/index.js";
import {
  createEntityAdmissionInventoryObserver,
  intent,
  requireEntityAdmissionInventoryCertificate,
} from "../dist/advanced.js";

class Fixture extends WarpAccessPort {
  override authorizeWrite(request: WarpWriteRequest): Promise<WarpWriteGrant> {
    if (request.graph !== "d1" || !/^register-[urwvb]$/.test(request.writer)) {
      throw new Error("outside fixture");
    }
    return Promise.resolve(
      new WarpWriteGrant({
        authority: "synthetic/" + request.writer,
        budget: { records: 64, bytes: 65536, work: 100000 },
      }),
    );
  }
}

async function write(
  at: string,
  slot: string,
  values: readonly string[],
  select: "all" | "without-v" | "only-v" = "all",
): Promise<void> {
  if ((slot !== "1" && slot !== "2") || values.length !== 5)
    throw new Error("bad position");
  const warp = await Warp.open(
    WarpAddress.of(GitStorage.at(at), "d1"),
    new Fixture(),
  );
  try {
    for (const [index, events] of values.entries()) {
      const source = "urwvb".charAt(index);
      if (select !== "all" && (source === "v") !== (select === "only-v"))
        continue;
      if (source === "r" && slot === "2") {
        if (events !== "-") throw new Error("writer retired");
        continue;
      }
      const writer = "register-" + source;
      const subject = "position:" + source + ":" + slot;
      const receipt = await warp
        .as(writer)
        .execute(
          intent.entity.add({ subject, properties: { source, slot, events } }),
        );
      if (
        !(receipt instanceof RetainedWriteReceipt) ||
        receipt.writer !== writer ||
        receipt.occurrences.length !== 1 ||
        receipt.occurrences[0]?.subject !== subject
      ) {
        throw new Error("writer position did not take effect");
      }
    }
  } finally {
    await warp.close();
  }
}

function token(value: unknown): string {
  if (typeof value !== "string" || !/^[a-zA-Z0-9:.,_-]{1,512}$/.test(value))
    throw new Error("bad field");
  return value;
}

async function observe(at: string): Promise<void> {
  const runtime = await Runtime.open({ at, writer: "observer" });
  try {
    const lane = await runtime.lane("d1");
    const stream = lane.observe(
      createEntityAdmissionInventoryObserver("positions"),
    );
    const rows: string[] = [];
    for await (const { value } of stream) {
      if (rows.length >= 9) throw new Error("too many admissions");
      const fields = value.initialProperties;
      const source = token(fields["source"]);
      const slot = token(fields["slot"]);
      if (
        Object.keys(fields).length !== 3 ||
        value.representation.subject !== "position:" + source + ":" + slot
      ) {
        throw new Error("bad admission");
      }
      rows.push(
        [
          "row",
          token(value.occurrence.id),
          source,
          slot,
          token(fields["events"]),
        ].join("\t"),
      );
    }
    const receipt = await stream.receipt;
    if (receipt.status !== "completed") throw new Error("no terminal evidence");
    const proof = requireEntityAdmissionInventoryCertificate(receipt);
    if (
      proof.schema !== "warp/entity-admission-inventory@1" ||
      proof.coveredDomain !== "retained-entity-add-admissions" ||
      proof.completeness !== "complete" ||
      proof.lane.name !== "d1" ||
      proof.selector.kind !== "lane" ||
      proof.admissionCount !== rows.length
    )
      throw new Error("inventory scope");
    rows.push(
      [
        "end",
        rows.length,
        token(proof.basis.id),
        token(proof.streamDigest),
      ].join("\t"),
    );
    process.stdout.write(rows.join("\n") + "\n\n");
  } finally {
    await runtime.close();
  }
}

const [operation, ...args] = process.argv.slice(2);
if (operation === "observe" && args.length > 0 && args.length <= 128) {
  for (const at of args) await observe(at);
} else if (operation === "write" && args[0] && args[1]) {
  await write(args[0], args[1], args.slice(2));
} else if (operation === "prefix" && args[0]) {
  await write(args[0], "2", ["-", "-", "x7", "-", "-"], "without-v");
} else if (
  operation === "finish" &&
  args[0] &&
  (args[1] === "-" || args[1] === "a4,a5")
) {
  await write(args[0], "2", ["-", "-", "-", args[1], "-"], "only-v");
} else {
  throw new Error("invalid study operation");
}
