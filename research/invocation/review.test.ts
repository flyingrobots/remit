import { beforeAll, expect, test } from "bun:test";
import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { runStudy } from "./study.ts";

const root = process.env.REMIT_ROOT;
const out = process.env.CAPTURE;
if (!root || !out)
  throw Error(
    "Provide the F1 reference worktree and an empty private capture directory",
  );
const expected = readFileSync(join(import.meta.dir, "predictions.tsv"), "utf8")
  .trimEnd()
  .split("\n");
let observed: Awaited<ReturnType<typeof runStudy>>;

beforeAll(async () => {
  observed = await runStudy(root, out);
  writeFileSync(
    join(out, "observations.tsv"),
    [expected[0], ...observed.rows, ""].join("\n"),
    { flag: "wx" },
  );
  writeFileSync(
    join(out, "checks.json"),
    JSON.stringify(observed.checks, null, 2) + "\n",
    { flag: "wx" },
  );
}, 30000);

test("one use survives as evidence across a second invocation", () => {
  expect(observed.checks).toEqual({
    judgments: ["Authorized", "Denied", "Underdetermined"],
    sameRequest: true,
    distinctRuns: true,
    sameInvocationKey: true,
    originalBytes: 1030,
    disclosure: ["WITHHELD", "WITHHELD", "WITHHELD"],
    accepted: [true, false],
    reuse: [false, false, false, false],
    totals: [
      [1, 1],
      [1, 1],
      [1, 1],
    ],
  });
});

test("all and only the predicted deliveries were observed", () => {
  expect(observed.rows.map((row) => row.split("\t")[0])).toEqual(
    expected.slice(1).map((row) => row.split("\t")[0]),
  );
});
for (const [index, line] of expected.slice(1).entries()) {
  test("observer delivery " + line.split("\t")[0], () => {
    expect(observed.rows[index]).toEqual(line);
  });
}
