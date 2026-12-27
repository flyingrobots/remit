import { assemble } from "../../claims/src/assemble.ts";
import { judgeSupport } from "../../claims/src/support.ts";

// The evidence is the opened step. A speech frame carries the tool's assertion.
export function attribute(
  artifactId: string,
  source: string,
  statement: string,
) {
  const speaker = "Recorder";
  const assessment = {
    confidence: "high",
    rationale: "Exact step from a synthetic invocation",
  };
  const extraction = {
    ...assessment,
    relationship: "direct",
    support: [{ lines: "L1", excerpt: statement }],
  };
  const body = {
    kind: "atom",
    claim: {
      subject: { kind: "named", sourceName: "Agent" },
      predicate: "was authorized to submit at cut 1",
    },
    extraction,
  };
  const root = {
    kind: "scope",
    frame: { kind: "speech", speaker: { kind: "named", sourceName: speaker } },
    body,
    extraction,
  };
  const draft = {
    schema: "contextual-claims/extraction-draft/v1",
    candidates: [{ root, assessment }],
  };
  const { result, errors } = assemble(draft, source, { artifactId });
  if (!result) throw Error(errors.join("\n"));
  const read = (frames: string[]) => {
    return judgeSupport(
      [result],
      { artifactId, path: "$.body.body", sentence: { affirmed: true, frames } },
      result.artifact.contentHash,
    );
  };
  const flat = read([]);
  const attributed = read([speaker]);
  function relation(judgment: ReturnType<typeof read>) {
    return judgment.determination.kind === "determinate"
      ? judgment.determination.relation
      : judgment.determination.kind;
  }
  return [flat.standing, relation(flat), relation(attributed)];
}
