import { expect, test } from "bun:test";
import { IssueDesk, Counter } from "./authority.ts";

const original = { request: "R", verdict: "Authorized", cut: 1 } as const;
const desk = () => new IssueDesk(() => original);

test("only a use from the designated desk can advance the counter once", () => {
  const issuer = desk();
  const counter = new Counter(issuer);
  const grant = issuer.issue();
  expect(grant).toBeDefined();
  expect(counter.attempt(original, "R")).toBe(false);
  expect(counter.attempt(desk().issue(), "R")).toBe(false);
  expect(counter.attempt({ ...grant }, "R")).toBe(false);
  expect(counter.attempt(grant, "changed")).toBe(false);
  expect(counter.attempt(grant, "R")).toBe(true);
  expect(counter.attempt(grant, "R")).toBe(false);
  expect(counter.effects).toBe(1);
});

test("a change of cut prevents even an unused grant from taking effect", () => {
  let cut = 1;
  const issuer = new IssueDesk(() => ({ ...original, cut }));
  const counter = new Counter(issuer);
  const grant = issuer.issue();
  cut = 2;
  expect(counter.attempt(grant, "R")).toBe(false);
  expect(counter.effects).toBe(0);
});

test("issuance consults the current judgment", () => {
  for (const verdict of [
    "Denied",
    "Underdetermined",
    "Inconsistent",
  ] as const) {
    const issuer = new IssueDesk(() => ({ ...original, verdict }));
    expect(issuer.issue()).toBeUndefined();
    expect(issuer.count).toBe(0);
  }
});
