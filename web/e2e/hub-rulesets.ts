import type { Reply } from './hub';

interface Rule {
  type: string;
  parameters?: Record<string, unknown>;
}

/** What GitHub knows of a ruleset. */
export interface FakeSet {
  id: number;
  name: string;
  target: string;
  source_type: string;
  source: string;
  enforcement: string;
  conditions: { ref_name: { include: string[]; exclude: string[] } };
  bypass_actors: { actor_id: number | null; actor_type: string; bypass_mode: string }[];
  rules: Rule[];
}

/** Rulesets that can be changed. They answer as GitHub did on 2026-12-25 (ADR-0047). */
export class HubRulesets {
  sets: FakeSet[] = [];
  private last = 100;
  people = ['ann', 'ben'];
  /** Checks that have run lately. */
  checks = ['build', 'test (ubuntu-24.04, stable)', 'lint'];
  /** Everything that was sent to change something. */
  readonly sent: { method: string; body: unknown }[] = [];

  add(set: Partial<FakeSet> & { name: string }) {
    this.last += 1;
    const usual = { target: 'branch', source_type: 'Repository', source: 'ann/shop', enforcement: 'active', bypass_actors: [], rules: [] };
    this.sets.push({ id: this.last, conditions: { ref_name: { include: ['refs/heads/main'], exclude: [] } }, ...usual, ...set });
    return this.last;
  }

  /** What counts for `main` now, rule by rule. */
  active() {
    const main = (set: FakeSet) => set.enforcement === 'active' && set.conditions.ref_name.include.some((name) => ['refs/heads/main', '~DEFAULT_BRANCH', '~ALL'].includes(name));
    return this.sets
      .filter(main)
      .flatMap(({ id, source, source_type, rules }) => rules.map((rule) => ({ ...rule, ruleset_id: id, ruleset_source_type: source_type, ruleset_source: source })));
  }

  private shown(set: FakeSet) {
    const page = `https://github.com/ann/shop/rules/${set.id}`;
    return { ...set, current_user_can_bypass: set.bypass_actors.some((one) => one.actor_id === 5) ? 'always' : 'never', _links: { html: { href: page } } };
  }

  answer(method: string, path: string, body: string): Reply | undefined {
    if (path.startsWith('/collaborators?')) return { body: this.people.map((login) => ({ login })) };
    // Most checks run for pull requests, and never for the branch itself.
    if (path.startsWith('/pulls?state=all')) return { body: [{ number: 12, head: { sha: 'c0ffee' } }] };
    if (path.startsWith('/commits/c0ffee/check-runs')) return { body: { check_runs: this.checks.map((name) => ({ name })) } };
    if (path.startsWith('/commits/main/check-runs')) return { body: { check_runs: [] } };
    if (/^\/commits\/\w+\/status/.test(path)) return { body: { statuses: [] } };
    const id = Number(path.match(/^\/rulesets\/(\d+)$/)?.[1]);
    const set = this.sets.find((one) => one.id === id);
    if (method === 'GET') return set && { body: this.shown(set) };
    if (!path.startsWith('/rulesets')) return undefined;
    const sent = body ? JSON.parse(body) : null;
    this.sent.push({ method, body: sent });
    if (method === 'DELETE' && set) {
      this.sets = this.sets.filter((one) => one !== set);
      return { status: 204 };
    }
    if (sent?.name && this.sets.some((one) => one.name === sent.name && one !== set)) {
      return { status: 422, body: { message: 'Validation Failed', errors: ['Name must be unique'] } };
    }
    if (method === 'POST') {
      const added = this.add(sent);
      return { status: 201, body: this.shown(this.sets.find((one) => one.id === added)!) };
    }
    if (!set) return { status: 404, body: { message: 'Not Found' } };
    // What is not said stays as it is.
    Object.assign(set, sent);
    return { body: this.shown(set) };
  }

  /** How many rules the other interface counts. */
  graphql(): Reply {
    const nodes = this.sets.map(({ id, rules }) => ({ databaseId: id, rules: { totalCount: rules.length } }));
    return { body: { data: { repository: { rulesets: { pageInfo: { hasNextPage: false, endCursor: null }, nodes } } } } };
  }
}
