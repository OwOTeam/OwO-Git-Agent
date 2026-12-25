import type { Reply } from './hub';
import { HubRulesets } from './hub-rulesets';

export interface FakeRule {
  type: string;
  parameters?: object;
  ruleset_id: number;
  ruleset_source_type: 'Repository' | 'Organization';
  ruleset_source: string;
}

export const rule = (type: string, parameters?: object, id = 7): FakeRule => ({
  type,
  parameters,
  ruleset_id: id,
  ruleset_source_type: id === 7 ? 'Repository' : 'Organization',
  ruleset_source: id === 7 ? 'ann/shop' : 'club',
});

/** What GitHub demands of the branch `main`, in both of its ways. Nothing at first. */
export class HubRules {
  /** Those that can be changed. The others below are only for reading. */
  readonly own = new HubRulesets();
  active: FakeRule[] = [];
  /** Names by number. */
  names: Record<number, string> = { 7: 'Keep main safe', 9: 'Rules of the club' };
  bypass = 'never';
  /** Rulesets that stop nothing at the moment. */
  resting: { id: number; name: string; enforcement: string }[] = [];
  /** The older protection: all of it, and the part for everybody. */
  older: { branchProtectionRule: object | null; refUpdateRule: object | null } = { branchProtectionRule: null, refUpdateRule: null };
  administrator = true;
  /** What the reviews of the pull request come to. */
  review = 'APPROVED';
  /** The last word of each person who may write. */
  opinions: string[] = ['APPROVED'];
  /** All others are new. */
  there = ['main', 'topic'];
  protected: string[] = [];
  /** GitHub does not answer questions about rules. */
  silent = false;
  /** A private repository without a paid plan. */
  planless = false;

  answer(method: string, path: string, body: string): Reply | undefined {
    const own = this.own.answer(method, path, body);
    if (own || method !== 'GET') return own;
    const ours = /^\/(rules|rulesets|branches)[/?]/.test(path);
    if (!ours) return undefined;
    if (this.silent) return { status: 503, body: { message: 'Not now' } };
    if (this.planless && !path.startsWith('/branches/')) {
      return { status: 403, body: { message: 'Upgrade to GitHub Pro or make this repository public to enable this feature.' } };
    }
    if (path.startsWith('/rules/branches/main?')) return { body: [...this.active, ...this.own.active()] };
    if (path.startsWith('/rules/branches/')) return { body: [] };
    if (path.startsWith('/rulesets?')) {
      const source = { target: 'branch', source_type: 'Repository', source: 'ann/shop' };
      return { body: [...this.resting.map((set) => ({ ...source, ...set })), ...this.own.sets] };
    }
    const id = Number(path.match(/^\/rulesets\/(\d+)$/)?.[1]);
    if (id) return this.names[id] ? { body: { id, name: this.names[id], current_user_can_bypass: this.bypass } } : { status: 404, body: {} };
    if (path.startsWith('/branches?protected=true')) return { body: (this.own.active().length ? ['main'] : this.protected).map((name) => ({ name, protected: true })) };
    const name = decodeURIComponent(path.replace('/branches/', ''));
    if (!this.there.includes(name) && !this.protected.includes(name)) return { status: 404, body: { message: 'Branch not found' } };
    return { body: { name, protected: this.protected.includes(name) } };
  }

  /** The question about the older protection. */
  graphql(variables: { ref?: string }): Reply {
    if (this.silent) return { status: 503, body: { message: 'Not now' } };
    const older = variables.ref === 'refs/heads/main' ? this.older : { branchProtectionRule: null, refUpdateRule: null };
    // Older rules can also wait for branches that are new. Here, none does.
    const waiting = { totalCount: 0, nodes: [] };
    return { body: { data: { repository: { viewerCanAdminister: this.administrator, ref: older, branchProtectionRules: waiting } } } };
  }
}
