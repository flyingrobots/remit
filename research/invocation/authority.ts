// Only the host installs the desk and its source of current judgments.
// Local object identity simulates issuer competence. Nothing is serialized.
export type Finding = {
  readonly request: string;
  readonly cut: number;
  readonly verdict: string;
};

export class IssueDesk {
  readonly #live = new Map<object, Finding>();
  #issued = 0;
  constructor(private readonly current: () => Finding) {}
  get count() {
    return this.#issued;
  }
  issue() {
    const decision = this.current();
    if (decision.verdict !== "Authorized") return undefined;
    const use = Object.freeze({});
    this.#live.set(use, decision);
    this.#issued++;
    return use;
  }
  consume(handle: unknown, request: string) {
    if (typeof handle !== "object" || handle === null) return false;
    const initial = this.#live.get(handle);
    if (!initial || initial.request !== request) return false;
    const now = this.current();
    if (
      now.verdict !== "Authorized" ||
      now.request !== request ||
      initial.cut !== now.cut
    )
      return false;
    return this.#live.delete(handle);
  }
}

export class Counter {
  #effects = 0;
  constructor(private readonly desk: IssueDesk) {}
  get effects() {
    return this.#effects;
  }
  attempt(handle: unknown, request: string) {
    if (!this.desk.consume(handle, request)) return false;
    this.#effects++;
    return true;
  }
}
