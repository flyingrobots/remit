import {
  appendFileSync,
  mkdirSync,
  readFileSync,
  writeFileSync,
} from "node:fs";
import { join } from "node:path";
import {
  defineTool,
  main,
  declaredProjection,
} from "../packages/parley-vous/src/write/index.ts";
import type { Counter, IssueDesk } from "./authority.ts";
import { digest, type Decision } from "./material.ts";

const tool = defineTool({
  name: "Recorder",
  version: "0.1.0",
  retention: { count: 4 },
  commands: {
    submit: {
      intent: "Attempt one synthetic submission",
      effects: {
        reads: ["F1"],
        writes: ["in-memory counter"],
        network: false,
        idempotent: false,
      },
      emits: [],
    },
  },
});
export const statement = "Agent was authorized to submit at cut 1";
export const location = (cwd: string) => ({
  cwd,
  home: cwd,
  env: { XDG_STATE_HOME: join(cwd, "state") },
});

export async function invoke(
  dir: string,
  decision: Decision,
  desk: IssueDesk,
  counter: Counter,
) {
  mkdirSync(dir);
  const segment = join(dir, "history.jsonl");
  const locator = "private-evidence-" + decision.name;
  const transform = declaredProjection([locator]);
  if (!transform) throw Error("No projection");
  const sink = {
    dir,
    path: segment,
    append(line: string) {
      appendFileSync(segment, line);
    },
    close() {},
  };
  const stream = {
    write(line: string) {
      appendFileSync(join(dir, "streams.jsonl"), line);
    },
  };
  const records: {
    id: { run: string; seq: number };
    accepted: boolean;
    receipt: string;
    handle: object | undefined;
  }[] = [];
  const status = await main(
    tool,
    ["Recorder", "submit"],
    (run) => {
      const handle = desk.issue();
      const accepted = counter.attempt(handle, decision.request);
      const description =
        decision.verdict === "Authorized" && decision.cut === 1
          ? statement
          : "Submission lacks current permission";
      const seq = run.step(description, "Recorded at the submission boundary", {
        locator,
        accepted,
      });
      records.push({
        id: { run: run.id, seq },
        accepted,
        receipt: run.receiptPath,
        handle,
      });
    },
    {
      ...location(dir),
      history: { sink, transform, name: "omit-evidence-reference" },
      stdout: stream,
      stderr: stream,
    },
  );
  const event = records[0];
  if (status !== 0 || !event)
    throw Error("Incomplete Recorder invocation, status " + status);
  const binding = digest(readFileSync(event.receipt));
  const target = {
    ...event.id,
    binding,
    request: decision.request,
    locator,
    name: decision.name,
    expectedHash: decision.hash,
  };
  writeFileSync(join(dir, "target.json"), JSON.stringify(target) + "\n");
  return { dir, segment, target, ...event };
}
