/** After so many milliseconds, a request that never came back holds nobody up any more. */
const STUCK = 60_000;

/** Which requests have not been answered yet, so that a clock does not send the same one again. */
export class UnderWay {
  private key: string | null = null;
  private count = 0;
  private since = 0;

  /** Returns what to call when the answer is there. */
  begin(key: string, now = Date.now()) {
    if (this.key !== key) [this.key, this.count] = [key, 0];
    this.count += 1;
    this.since = now;
    return () => {
      if (this.key === key) this.count = Math.max(0, this.count - 1);
    };
  }

  has(key: string | null, now = Date.now()) {
    return key !== null && this.key === key && this.count > 0 && now - this.since < STUCK;
  }
}
