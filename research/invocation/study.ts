import { basename, join } from "node:path";
import {
  mkdirSync,
  writeFileSync,
  readFileSync,
  unlinkSync,
  appendFileSync,
} from "node:fs";
import { repoReceiptDir } from "../packages/parley-vous/src/read/index.ts";
import { Counter, IssueDesk } from "./authority.ts";
import { evaluate, deliver } from "./material.ts";
import { invoke } from "./record.ts";
import { review, invocationKey } from "./review.ts";

export async function runStudy(root: string, out: string) {
  const original = evaluate(root, "base");
  let current = original;
  const issuer = new IssueDesk(() => current);
  const counter = new Counter(issuer);
  const count = () => [issuer.count, counter.effects];
  const first = await invoke(join(out, "one"), original, issuer, counter);
  const totals = [count()];
  const { target, id, dir } = first;
  const receipt = readFileSync(first.receipt, "utf8");
  const history = readFileSync(first.segment, "utf8");
  if (history.includes(target.locator) || !receipt.includes(target.locator))
    throw Error("Failed locator projection");
  const archive = join(out, "archive");
  deliver(root, archive);
  writeFileSync(join(archive, "selector"), original.name);
  writeFileSync(join(archive, "decision"), original.bytes);

  current = evaluate(root, "withdrawn");
  const unknown = evaluate(root, "later-minus-inventory.2.123");
  const decisions = [original, current, unknown];
  const rows: string[] = [];
  const save = (name: string, fields: string[]) =>
    rows.push([name, ...fields].join("\t"));
  const files = (folder: string) => new Map([[target.locator, folder]]);
  const read = () => review(root, dir, id, target, files(archive));
  save("original", read());
  const isolated = join(out, "projected");
  mkdirSync(isolated);
  save(
    "projected",
    review(root, isolated, id, null, new Map(), [first.segment]),
  );
  if (original.restricted !== "WITHHELD") throw Error("Private disclosure");
  save("restricted", [original.restricted.toLowerCase(), "-", "-", "-"]);

  function change(name: string, mutate: (folder: string) => void) {
    const folder = join(out, name);
    deliver(root, folder);
    writeFileSync(join(folder, "selector"), original.name);
    writeFileSync(join(folder, "decision"), original.bytes);
    mutate(folder);
    save(name, review(root, dir, id, target, files(folder)));
  }
  change("missing-packet", (f) => unlinkSync(join(f, "historical.mktctx")));
  change("altered-packet", (f) =>
    appendFileSync(join(f, "historical.mktctx"), "x"),
  );
  change("altered-registry", (f) =>
    appendFileSync(join(f, "registry.txt"), "x"),
  );
  change("other-cut", (f) => writeFileSync(join(f, "selector"), current.name));
  change("other-receipt", (f) =>
    writeFileSync(join(f, "decision"), current.bytes),
  );
  save(
    "wrong-run",
    review(
      root,
      dir,
      { ...id, run: "00000000000000000000000000" },
      target,
      files(archive),
    ),
  );
  save(
    "wrong-sequence",
    review(root, dir, { ...id, seq: id.seq + 100 }, target, files(archive)),
  );
  function edited(name: string, body: string) {
    const cwd = join(out, name);
    mkdirSync(repoReceiptDir(cwd), { recursive: true });
    writeFileSync(join(repoReceiptDir(cwd), basename(first.receipt)), body);
    save(name, review(root, cwd, id, target, files(archive)));
  }
  edited(
    "truncated",
    receipt.trimEnd().split("\n").slice(0, -1).join("\n") + "\n",
  );
  edited("edited-reference", receipt.replace(target.locator, "other-evidence"));
  const reuse = [first.handle, original.bytes, receipt, history].map((value) =>
    counter.attempt(value, original.request),
  );
  totals.push(count());
  const second = await invoke(join(out, "two"), current, issuer, counter);
  save("after-repeat", read());
  totals.push(count());
  return {
    rows,
    checks: {
      judgments: decisions.map((d) => d.verdict),
      sameRequest: decisions.every((d) => d.request === original.request),
      distinctRuns: first.id.run !== second.id.run,
      sameInvocationKey:
        invocationKey(first.dir, first.id.run) ===
        invocationKey(second.dir, second.id.run),
      originalBytes: original.bytes.length,
      disclosure: decisions.map((d) => d.restricted),
      accepted: [first.accepted, second.accepted],
      reuse,
      totals,
    },
  };
}
