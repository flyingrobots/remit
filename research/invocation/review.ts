import { readFileSync } from "node:fs";
import {
  loadReceipts,
  openOne,
  exactText,
  type RecordRef,
} from "../packages/parley-vous/src/read/index.ts";
import { REDACTED } from "../packages/parley-vous/src/write/index.ts";
import { attribute } from "./attribution.ts";
import { digest, reconstruct, type Target } from "./material.ts";
import { location, statement } from "./record.ts";

type Archive = Target & RecordRef & { readonly binding: string };
function gap(reason: string) {
  return ["unresolved", "-", "-", reason];
}
export function review(
  root: string,
  cwd: string,
  id: RecordRef,
  target: Archive | null,
  delivery: ReadonlyMap<string, string>,
  history: string[] = [],
) {
  const load = loadReceipts({ ...location(cwd), history });
  const runs = new Map(load.bundles.map((b) => [b.run, b]));
  const opened = openOne(id, runs);
  if (opened.outcome !== "opened" || !opened.record) return gap(opened.outcome);
  const bundle = runs.get(id.run);
  const step = opened.record;
  if (
    !bundle?.terminated ||
    bundle.status !== 0 ||
    bundle.defects.length ||
    bundle.quarantined.length ||
    load.defects.length ||
    step.validation.state !== "validated"
  )
    return gap("incomplete");
  if (
    (target && (target.run !== id.run || target.seq !== id.seq)) ||
    step.event !== "receipt.step"
  )
    return gap("unbound-run");
  if (
    !step.projected &&
    (!target || digest(readFileSync(step.file)) !== target.binding)
  )
    return gap("unbound-run");
  const head = bundle.records.find((r) => r.event === "receipt.head");
  if (head?.record.tool !== "Recorder" || head.validation.state !== "validated")
    return gap("unknown-source");
  const { decision, detail } = step.record;
  if (
    decision !== statement ||
    !detail ||
    typeof detail !== "object" ||
    !("locator" in detail)
  )
    return gap("unrecognized-step");
  const reading = attribute(
    id.run + "/" + id.seq,
    exactText(step.record),
    decision,
  );
  if (step.projected && detail.locator === REDACTED)
    return [...reading, "reference-redacted"];
  if (
    !target ||
    step.projected ||
    bundle.redacted ||
    detail.locator !== target.locator
  )
    return gap("unbound-run");
  const dir = delivery.get(detail.locator);
  return [
    ...reading,
    dir ? reconstruct(root, dir, target) : "unresolved-reference",
  ];
}

export function invocationKey(dir: string, run: string) {
  const source = loadReceipts(location(dir)).bundles.find((b) => b.run === run);
  const key = source?.records.find((r) => r.event === "receipt.head")?.record
    .inv;
  if (typeof key !== "string" || !/^[0-9a-f]{64}$/.test(key))
    throw Error("Missing invocation identity");
  return key;
}
