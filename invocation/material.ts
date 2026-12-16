import { createHash } from "node:crypto";
import { execFileSync } from "node:child_process";
import { readFileSync, copyFileSync, existsSync, mkdirSync } from "node:fs";
import { join } from "node:path";

export function digest(bytes: Uint8Array) {
  return createHash("sha256").update(bytes).digest("hex");
}

type Case = "base" | "withdrawn" | "later-minus-inventory.2.123";
const cuts = { base: 1, withdrawn: 2, "later-minus-inventory.2.123": 2 };

function decision(output: string, name: Case) {
  const lines = output.split("\n").filter((row) => row.startsWith(name + "\t"));
  const fields = lines[0]?.split("\t") ?? [];
  const [, , verdict, , request, hash, hex, restricted] = fields;
  if (
    lines.length !== 1 ||
    fields.length !== 10 ||
    !verdict ||
    !request ||
    !/^[a-f0-9]{64}$/.test(request) ||
    !hex ||
    !restricted
  )
    throw Error("Malformed portable response");
  const bytes = Buffer.from(hex, "hex");
  if (bytes.toString("hex") !== hex || digest(bytes) !== hash)
    throw Error("Decision digest mismatch");
  return { name, cut: cuts[name], verdict, request, hash, bytes, restricted };
}

const limits = {
  encoding: "utf8",
  timeout: 30000,
  maxBuffer: 16 * 1024 * 1024,
} as const;
export function evaluate(root: string, name: Case) {
  const output = execFileSync(
    join(root, "target/debug/examples/portable"),
    [join(root, "portable"), "2"],
    limits,
  );
  return decision(output, name);
}
export type Decision = ReturnType<typeof evaluate>;

export function deliver(root: string, dir: string) {
  mkdirSync(dir);
  for (const name of ["historical.mktctx", "registry.txt"])
    copyFileSync(join(root, "portable", name), join(dir, name));
}

export interface Target {
  readonly request: string;
  readonly locator: string;
  readonly expectedHash: string;
  readonly name: Case;
}

// The caller controls the references. A locator supplied by the tool cannot select a path.
export function reconstruct(root: string, dir: string, target: Target) {
  const packet = join(dir, "historical.mktctx");
  if (!existsSync(packet)) return "packet-missing";
  const trusted = join(root, "portable");
  const anchors = readFileSync(join(trusted, "anchors.txt"), "utf8").split(
    "\n",
  );
  for (const [index, file] of ["historical.mktctx", "registry.txt"].entries()) {
    const entry = join(dir, file);
    if (
      !existsSync(entry) ||
      digest(readFileSync(entry)) !== anchors[index]?.split(" ")[0]
    )
      return "untrusted-material";
  }
  if (readFileSync(join(dir, "selector"), "utf8") !== target.name)
    return "wrong-case";
  for (const name of ["anchors.txt", "consume.py"])
    copyFileSync(join(trusted, name), join(dir, name));
  const result = decision(
    execFileSync(
      process.env.REMIT_PYTHON ?? "python3.13",
      ["-IBS", "consume.py", ".", "2"],
      {
        ...limits,
        cwd: dir,
      },
    ),
    target.name,
  );
  if (
    result.request !== target.request ||
    result.hash !== target.expectedHash ||
    !result.bytes.equals(readFileSync(join(dir, "decision")))
  )
    return "wrong-bytes";
  return result.verdict;
}
